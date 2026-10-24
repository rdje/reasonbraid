const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const REPOSITORY = path.resolve(__dirname, '../../../..');
const {loadSearchJS} = require(path.join(REPOSITORY, 'target/dev_tooling/docs_confirmation/browser_search/upstream_adapter.js'));

function serial(value) {
    if (value === null || typeof value !== 'object') return value;
    if (value.constructor?.name === 'RoaringBitmap') return {$bitmap: [...value.entries()]};
    if (value instanceof Map) return {$map: [...value.entries()].map(([k,v]) => [serial(k),serial(v)])};
    if (Array.isArray(value)) return value.map(serial);
    return Object.fromEntries(Object.entries(value).map(([key,item]) => [key,serial(item)]));
}

function inputManifest(root) {
    const device = fs.statSync(REPOSITORY).dev;
    const files = {};
    function walk(directory) {
        const metadata = fs.lstatSync(directory);
        assert(metadata.isDirectory() && !metadata.isSymbolicLink() && metadata.dev === device);
        for (const name of fs.readdirSync(directory).sort()) {
            assert.notEqual(name, '.git');
            const file = path.join(directory, name);
            const entry = fs.lstatSync(file);
            assert.equal(entry.dev, device);
            if (entry.isDirectory() && !entry.isSymbolicLink()) walk(file);
            else {
                assert(entry.isFile() && !entry.isSymbolicLink());
                const data = fs.readFileSync(file);
                files[path.relative(root,file).split(path.sep).join('/')] = {
                    bytes:data.length,sha256:crypto.createHash('sha256').update(data).digest('hex')};
            }
        }
    }
    walk(root);
    return files;
}

(async () => {
    const root = path.resolve(REPOSITORY, process.argv[2]);
    const destination = path.resolve(REPOSITORY, process.argv[3]);
    const outputBase = path.join(REPOSITORY, 'target/dev_tooling/docs_confirmation/browser_search');
    assert(root.startsWith(REPOSITORY + path.sep), 'corpus must stay in the repository');
    assert(destination.startsWith(outputBase + path.sep) && destination.endsWith('.json'),
        'output must stay in owned JSON evidence');
    let current = REPOSITORY;
    for (const component of path.relative(REPOSITORY,path.dirname(destination)).split(path.sep)) {
        current = path.join(current,component);
        const info = fs.lstatSync(current);
        assert(info.isDirectory() && !info.isSymbolicLink() && info.dev === fs.statSync(REPOSITORY).dev);
        assert(!fs.existsSync(path.join(current,'.git')));
    }
    try {
        const info = fs.lstatSync(destination);
        assert(info.isFile() && !info.isSymbolicLink() && info.dev === fs.statSync(REPOSITORY).dev);
    } catch (error) {
        if (error.code !== 'ENOENT') throw error;
    }
    assert(!destination.startsWith(root + path.sep), 'output must not alter its input corpus');
    const sourceFiles = inputManifest(root);
    const loaded = await loadSearchJS(root, '');
    const search = loaded.diagnosticDocSearch;
    const count = search.database.getData('name').length;
    const columns = {names: [], paths: [], entries: [], functions: [], types: [], descriptions: []};
    const methods = {names: 'getName', paths: 'getPathData', entries: 'getEntryData',
        functions: 'getFunctionData', types: 'getTypeData', descriptions: 'getDesc'};
    for (let id = 0; id < count; id++) {
        for (const [column,method] of Object.entries(methods)) {
            columns[column].push(serial(await search[method](id)));
        }
    }
    const census = Object.fromEntries(Object.entries(columns).map(([key,values]) =>
        [key,values.filter(value => value !== null && value !== undefined && value !== '').length]));
    for (const [key,column] of Object.entries({names:'name', paths:'path', entries:'entry',functions:'function',types:'type'})) {
        assert.equal(census[key],search.database.getData(column).length,key);
    }
    const queries = {};
    for (const query of ['TenantId','ApiClient','ApiState','McpTools','Node','Adapter',
        'SemanticLosses','CompiledArtifact','reasonbraid_cert_spike','Error','Value','Refusal',
        'CompileRequest -> Result','-> Result','->!','any -> !','()','->()',
        'is_process_terminal','CloseOutcome -> bool','AgentProfile','outcome','fn:outcome',
        'opaque','value','Hidden','bool','-> bool','Hidden -> bool','->','() -> ()']) {
        const found = await loaded.doSearch(query,null,'reasonbraid_core');
        queries[query] = Object.fromEntries(Object.entries(found.resultsTable).map(([tab,rows]) =>
            [tab,rows.map(row => Object.fromEntries(['crate','name','path','exactPath','ty','href','desc',
                'displayType','displayMappedNames','displayWhereClause'].filter(key => row[key] !== undefined)
                .map(key => [key,row[key]])))]));
    }
    assert.deepEqual(inputManifest(root), sourceFiles, 'corpus changed during decode');
    const result = {count,census,columns,queries,sourceFiles,crates: await search.getCrateNameList()};
    const pending = destination + '.next';
    const descriptor = fs.openSync(pending, 'wx', 0o600);
    try {
        fs.writeFileSync(descriptor, JSON.stringify(result)+'\n');
        fs.fsyncSync(descriptor);
    } finally {
        fs.closeSync(descriptor);
    }
    fs.renameSync(pending, destination);
    console.log(JSON.stringify({count,census,crates:result.crates,queryCounts:Object.fromEntries(
        Object.entries(queries).map(([q,tabs])=>[q,Object.fromEntries(Object.entries(tabs).map(([tab,rows])=>[tab,rows.length]))]))}));
})().catch(error => {console.error(error);process.exitCode=1;});
