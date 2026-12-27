"""Exercise the adapter without opening a Daytona account or sending credentials."""
import json
from pathlib import Path
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock

import app


class SandboxTest(unittest.TestCase):
    def test_repair(self):
        with tempfile.TemporaryDirectory() as cwd, app.private_daemon(
            app.ROOT / "target/debug/examples/replay"
        ) as address:
            client = app.ToolSession(*address)
            definition = json.loads((app.PROJECT / "coding.json").read_text())
            definition["model"] = {"provider": "replay", "model": "coding"}
            client.start(definition)

            def execute(command, cwd, timeout):
                self.assertEqual(command, "python3 -B -E -s -m unittest test_shipping")
                result = subprocess.run(command.split(), cwd=cwd, timeout=timeout,
                                        capture_output=True, text=True)
                return SimpleNamespace(exit_code=result.returncode, result=result.stderr)

            service = Mock()
            box = service.create.return_value
            box.get_work_dir.return_value = cwd
            box.fs.upload_file.side_effect = lambda data, path: Path(path).write_bytes(data)
            box.fs.download_file.side_effect = lambda path: Path(path).read_bytes()
            box.process.exec.side_effect = execute
            app.run(client, service, None)
            service.delete.assert_called_once_with(box, wait=True)

    def test_cleanup_on_failure(self):
        service = Mock()
        box = service.create.return_value
        box.get_work_dir.side_effect = TimeoutError
        with self.assertRaises(TimeoutError):
            app.run(None, service, None)
        service.delete.assert_called_once_with(box, wait=True)


if __name__ == "__main__":
    unittest.main()
