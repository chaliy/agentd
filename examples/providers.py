"""Explicit model selection for the Python examples. Never infer consent from keys."""
import os
import subprocess

PROVIDERS = {
    "openrouter": ("openrouter", "OPENROUTER_API_KEY", "OPENROUTER_MODEL", "meta/muse-ember-1.1"),
    "openai": ("openai", "OPENAI_API_KEY", "OPENAI_MODEL", "gpt-6-luna"),
    "anthropic": ("anthropic", "ANTHROPIC_API_KEY", "ANTHROPIC_MODEL", "claude-sonnet-5-6"),
}


def provider_name(value):
    # Keep older scripts working without advertising model names as providers.
    return {"ember": "openrouter", "claude": "anthropic"}.get(value, value)


def options(parser, offline="--offline"):
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--provider", type=provider_name, choices=PROVIDERS, help="send data to a live model (may incur charges)")
    group.add_argument("--live", dest="provider", action="store_const", const="openai",
                       help="alias for --provider openai")
    group.add_argument(offline, dest="provider", action="store_const", const=None,
                       help="use scripted replies")


def read_key(key_var, doppler=None):
    if doppler:
        project, config = doppler
        try:
            key = subprocess.check_output(
                ["doppler", "secrets", "get", key_var, "--plain",
                 "--project", project, "--config", config],
                text=True,
            ).strip()
        except (OSError, subprocess.CalledProcessError):
            raise SystemExit(f"Could not read {key_var}. Check the Doppler CLI and access.") from None
    else:
        key = os.getenv(key_var)
    if not key:
        raise SystemExit(f"Missing {key_var}")
    return key


def configure(client, definition, provider, doppler=None):
    driver, key_var, model_var, default = PROVIDERS[provider_name(provider)]
    key = read_key(key_var, doppler)
    definition["model"] = {"provider": driver, "model": os.getenv(model_var) or default}
    client.call("PUT", f"/v1/secrets/{driver}", {"value": key, "bind": {"model": driver}})
