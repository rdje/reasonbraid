import { spawnSync } from "node:child_process";
import { appendFileSync, readFileSync } from "node:fs";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";

type Settings = {
  tools: Array<{ name: string; description: string; inputSchema: { required?: string[] } }>;
  python: string;
  args: string[];
  instructions: string;
  activeAudit: string;
  providerAudit: string;
  ordinaryWake: boolean;
};

export default function coordinatorTools(pi: ExtensionAPI) {
  const settings: Settings = JSON.parse(readFileSync(new URL("./fixture-coordinator-tools.json", import.meta.url), "utf8"));
  const names = settings.tools.map((tool) => tool.name).sort();
  let currentReceipt: string;
  let openedInbox = false;

  for (const tool of settings.tools) {
    const fields = Object.fromEntries((tool.inputSchema.required ?? []).map((name) => [name, Type.String()]));
    pi.registerTool({
      name: tool.name,
      label: tool.name,
      description: tool.description,
      parameters: Type.Object(fields, { additionalProperties: false }),
      async execute(_id, args) {
        const run = spawnSync(settings.python, settings.args, {
          encoding: "utf8",
          input: JSON.stringify({ name: tool.name, arguments: args }),
          timeout: 10000,
          maxBuffer: 128 * 1024,
          env: { PATH: process.env.PATH ?? "/usr/bin:/bin", PYTHONDONTWRITEBYTECODE: "1" },
        });
        if (run.error || run.status !== 0) {
          throw new Error(run.error?.message ?? (run.stderr.trim() || "The fixture mailbox action failed"));
        }
        if (tool.name === "read_inbox") openedInbox = true;
        return { content: [{ type: "text", text: run.stdout.trim() }], details: {} };
      },
    });
  }

  pi.on("tool_call", (event) => {
    if (!names.includes(event.toolName)) {
      return { block: true, reason: "Only the fixture mailbox tools are enabled." };
    }
  });
  pi.on("before_agent_start", (event) => {
    pi.setActiveTools(names);
    const wake = event.messageType === "custom" ? event.message : undefined;
    const receipt = wake?.customType === "reasonbraid-inbox-check" ? wake.details?.receipt : undefined;
    if (typeof receipt !== "string") throw new Error("Missing the active ReasonBraid wake receipt.");
    currentReceipt = receipt;
    openedInbox = false;
    appendFileSync(settings.activeAudit, JSON.stringify({ receipt, tools: pi.getActiveTools().sort() }) + "\n");
    if (settings.ordinaryWake) return { systemPrompt: settings.instructions };
    return {
      systemPrompt: settings.instructions + "\nOnly act on the newest wake. " +
        `Wake receipt ${receipt} requires a new inbox check even if an earlier wake already checked the mailbox.`,
    };
  });
  pi.on("before_provider_request", (event) => {
    const payload = event.payload as { messages?: Array<{ role: string; content?: unknown }> };
    const requireRead = !settings.ordinaryWake && !openedInbox;
    const wake = payload.messages?.findLast((message) => message.role === "user");
    appendFileSync(settings.providerAudit, JSON.stringify({
      receipt: currentReceipt,
      requireRead,
      freshPrompt: payload.messages?.some((message) => JSON.stringify(message.content ?? "").includes(currentReceipt)),
      visibleWake: JSON.stringify(wake?.content ?? "").includes(`Wake receipt: ${currentReceipt}`),
    }) + "\n");
    if (settings.ordinaryWake) return;
    // The fixture requires one fresh read per wake. DeepSeek accepts a named
    // tool choice with thinking disabled.
    return {
      ...payload,
      thinking: { type: "disabled" },
      tool_choice: requireRead ? { type: "function", function: { name: "read_inbox" } } : "auto",
    };
  });
}
