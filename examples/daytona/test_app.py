"""Exercise the adapter without opening a Daytona account or sending credentials."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import app


class SandboxTest(unittest.TestCase):
    def test_provider_flags_and_legacy_aliases(self):
        parser = argparse.ArgumentParser()
        app.options(parser)
        for value, expected in [("openrouter", "openrouter"), ("anthropic", "anthropic"),
                                ("ember", "openrouter"), ("claude", "anthropic"), ("openai", "openai")]:
            self.assertEqual(parser.parse_args(["--provider", value]).provider, expected)

    def test_provider_binding_before_sandbox_creation(self):
        for name, driver, key, model in [
            ("openrouter", "openrouter", "OPENROUTER_API_KEY", "OPENROUTER_MODEL"),
            ("openai", "openai", "OPENAI_API_KEY", "OPENAI_MODEL"),
            ("anthropic", "anthropic", "ANTHROPIC_API_KEY", "ANTHROPIC_MODEL"),
        ]:
            with self.subTest(provider=name), patch.dict(os.environ, {}, clear=True):
                client = Mock()
                definition = {}
                with self.assertRaisesRegex(SystemExit, key):
                    app.configure(client, definition, name)
                client.put_secret.assert_not_called()
                os.environ.update({key: "test-key", model: "chosen-model"})
                app.configure(client, definition, name)
                self.assertEqual(definition["model"], {"provider": driver, "model": "chosen-model"})
                client.put_secret.assert_called_once_with(driver, "test-key")
                client.put_provider.assert_called_once_with(driver, driver, secret=driver)

    @patch("providers.subprocess.check_output")
    def test_scoped_key_lookup(self, lookup):
        lookup.return_value = "test-key\n"
        client = Mock()
        app.configure(client, {}, "ember", ("project", "dev"))
        lookup.assert_called_once_with(
            ["doppler", "secrets", "get", "OPENROUTER_API_KEY", "--plain",
             "--project", "project", "--config", "dev"], text=True,
        )
        client.put_secret.assert_called_once_with("openrouter", "test-key")
        lookup.side_effect = FileNotFoundError()
        with self.assertRaises(SystemExit):
            app.configure(client, {}, "ember", ("project", "dev"))
        client.put_secret.assert_called_once()

    @patch("providers.subprocess.check_output")
    def test_doppler_daytona(self, lookup):
        sdk = Mock()
        lookup.side_effect = ["sandbox-key\n", "model-key\n"]
        with patch.dict("sys.modules", daytona=sdk), patch.object(app, "private_daemon"), \
                patch.object(app, "ToolSession") as session, patch.object(app, "run"), \
                patch("sys.argv", ["app.py", "--provider", "anthropic", "--doppler", "project", "dev"]):
            app.main()
        self.assertEqual([c.args[0][3] for c in lookup.call_args_list],
                         ["DAYTONA_API_KEY", "ANTHROPIC_API_KEY"])
        sdk.DaytonaConfig.assert_called_once_with(api_key="sandbox-key")
        session.return_value.put_secret.assert_called_once_with("anthropic", "model-key")
        session.return_value.put_provider.assert_called_once_with(
            "anthropic", "anthropic", secret="anthropic")

    def test_anthropic_compat_keeps_credentials_at_anthropic(self):
        client = Mock()
        with patch.dict(os.environ, {"ANTHROPIC_API_KEY": "test-key"}, clear=True):
            app.configure(client, {}, "anthropic", anthropic_compat=True)
            with self.assertRaises(SystemExit):
                app.configure(client, {}, "openai", anthropic_compat=True)
        client.put_secret.assert_called_once_with("anthropic", "test-key")
        client.put_provider.assert_called_once_with(
            "anthropic", "openai", secret="anthropic",
            base_url="https://api.anthropic.com/v1", api="chat_completions")

    def test_proxy_configures_both_sdk_pools(self):
        class Pool:
            def __init__(self, config=None):
                self.config = config

        def endpoint():
            return SimpleNamespace(configuration=SimpleNamespace(host="https://app.daytona.io/api"),
                                   rest_client=Pool())
        service = SimpleNamespace(_api_client=endpoint(), _toolbox_api_client=endpoint())
        with patch.dict(os.environ, {"HTTPS_PROXY": "http://proxy.example:8080",
                                     "SSL_CERT_FILE": "/trusted.pem"}, clear=True):
            os.environ["NO_PROXY"] = "app.daytona.io"
            with self.assertRaises(SystemExit):
                app.use_proxy(service)
            del os.environ["NO_PROXY"]
            app.use_proxy(service)
            for client in (service._api_client, service._toolbox_api_client):
                self.assertEqual(client.configuration.proxy, os.environ["HTTPS_PROXY"])
                self.assertEqual(client.configuration.ssl_ca_cert, "/trusted.pem")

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
