"""Original private bounded firmware parts; no VM/source/Node permission."""
from contextlib import ExitStack
import fcntl
import os

from harness_mailbox_input import MailboxInput
import harness_mailbox_firmware_wire as wire
import harness_private_store as store
from harness_provider_fixture import HeldBytes


class MailboxFirmware:
    """Own manifest/part FDs, borrowing the exact original input and its first cut."""
    __slots__=('_input','_stack','_closed','_files')

    def __init__(self,original_input):
        if hasattr(self,'_stack'):
            raise TypeError('mailbox firmware cannot be reinitialized')
        for name,value in (('_input',original_input),('_stack',ExitStack()),('_closed',False),('_files',())):
            object.__setattr__(self,name,value)
        try:
            if type(original_input) is not MailboxInput:
                raise store.Refused('original mailbox input required for firmware')
            original_input.check_preparation()
            manifest,parts=wire.split_input(original_input.data)
            definitions=[(wire.FIRMWARE_NAME,wire.MANIFEST_FILE,manifest,wire.MAX_MANIFEST_BYTES)]
            definitions.extend((wire.part_name(i),wire.part_file(i),part,wire.PART_BYTES) for i,part in enumerate(parts))
            files=[]
            for firmware_name,name,data,maximum in definitions:
                original_input.check_preparation()
                original_input.work.create_file(name,data,maximum=maximum)
                held=self._stack.enter_context(HeldBytes(original_input.work,name,data,maximum=maximum))
                files.append((firmware_name,held))
            object.__setattr__(self,'_files',tuple(files))
            self.check_preparation()
        except BaseException:
            self.close()
            raise

    def check(self):
        """Original files/bytes/flags inspection after cut, no new-use authority."""
        if self._closed or not self._files:
            raise store.Refused('closed or incomplete original mailbox firmware')
        self._input.check()
        manifest,parts=wire.split_input(self._input.data)
        expected=[(wire.FIRMWARE_NAME,wire.MANIFEST_FILE,manifest)]
        expected.extend((wire.part_name(i),wire.part_file(i),part) for i,part in enumerate(parts))
        if len(self._files)!=len(expected):
            raise store.Refused('original bounded mailbox firmware files required')
        for (name,held),(wanted,file_name,data) in zip(self._files,expected):
            if (name!=wanted or held.work is not self._input.work or held.name!=file_name
                    or held.expected!=data or os.get_inheritable(held.fd)
                    or fcntl.fcntl(held.fd,fcntl.F_GETFL) & os.O_ACCMODE != os.O_RDONLY):
                raise store.Refused('original read-only mailbox firmware binding changed')
            held.check()
        self._input.check()

    def check_preparation(self):
        self._input.check_preparation()
        self.check()
        self._input.check_preparation()

    @property
    def descriptor_data(self):
        """Borrowed numbers for inspection only; never an inheritance permit."""
        self.check()
        return tuple(held.fd for _,held in self._files)

    def arguments(self):
        """Fixed fw_cfg argument DATA from actual original held file names."""
        self.check_preparation()
        result=[]
        for name,held in self._files:
            path=str(store.ROOT/self._input.work.relative/held.name).replace(',',',,')
            result.extend(['-fw_cfg','name='+name+',file='+path])
        self.check_preparation()
        return result

    def close(self):
        if self._closed:return
        object.__setattr__(self,'_closed',True)
        self._stack.close()

    def __enter__(self):
        try:
            self.check_preparation()
            return self
        except BaseException:
            self.close()
            raise

    def __exit__(self,*_):self.close()
    def __setattr__(self,*_):raise AttributeError('mailbox firmware is read-only')
    def __delattr__(self,*_):raise AttributeError('mailbox firmware is read-only')
    def __copy__(self):raise TypeError('mailbox firmware cannot be copied')
    def __deepcopy__(self,_):raise TypeError('mailbox firmware cannot be copied')
    def __reduce_ex__(self,_):raise TypeError('mailbox firmware cannot be serialized')
    def __init_subclass__(cls,**_):raise TypeError('mailbox firmware cannot be extended')
    def __repr__(self):return '<MailboxFirmware original private parts; no VM/source permission>'
