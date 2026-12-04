#!/usr/bin/env python3
"""Writes made-up atuin data and Aguin settings into a throwaway home folder.

The README screenshots come from this data, so that they show no real history.
Usage: demo-data.py HOME --scene history|threads|search
"""

import argparse
import json
import random
import sqlite3
import uuid
from datetime import datetime, timedelta, timezone
from pathlib import Path

# A fixed clock and seed, so that the screenshots stay the same from one run to the next.
NOW = datetime(2026, 12, 3, 17, 40, tzinfo=timezone.utc)
RANDOM = random.Random(7)
LOCAL_HOST = "0b5e6c1f9a2d4e7f8c3b1a6d5e4f3a2b"
OTHER_HOST = "7c2d9e4f-1a3b-4c5d-8e6f-0a1b2c3d4e5f"
FEATURED = "5f0c2a8e-3b1d-4e6a-9c7f-2d8b4a1e6c30"
SELECTED_COMMAND = "0193e2c4-7a51-7d2e-b8f4-46c1d9a0e211"


def hyphenate(hex_id):
    return f"{hex_id[:8]}-{hex_id[8:12]}-{hex_id[12:16]}-{hex_id[16:20]}-{hex_id[20:]}"


def nanos(moment):
    return int(moment.timestamp() * 1_000_000_000)


def millis(moment):
    return int(moment.timestamp() * 1000)


def write_history(path, home):
    code = f"{home}/code"
    mac, devbox, pi = "atlas:alex", "devbox:alex", "pi:pi"
    # The newest commands, as the screenshot shows them: (minutes ago, command, directory, host, exit, seconds).
    recent = [
        (2, "git push -u origin retry-backoff", f"{code}/weather-api", mac, 0, 2.1),
        (3, 'git commit -m "Retry idempotent requests with backoff"', f"{code}/weather-api", mac, 0, 0.3),
        (4, "cargo clippy --all-targets", f"{code}/weather-api", mac, 0, 6.8),
        (6, "cargo test", f"{code}/weather-api", mac, 0, 4.2),
        (9, "cargo test", f"{code}/weather-api", mac, 101, 3.9),
        (11, "atuin resume", f"{code}/weather-api", mac, 0, 1260),
        (35, 'rg "send()" src', f"{code}/weather-api", mac, 0, 0.05),
        (38, "docker compose up -d postgres", f"{code}/weather-api", mac, 0, 3.4),
        (41, "helm upgrade weather ./charts/weather -n weather", "/home/alex/infra", devbox, 0, 18.6),
        (44, "helm upgrade weather ./charts/weather -n weather", "/home/alex/infra", devbox, 1, 4.1),
        (46, "kubectl logs deploy/weather-api -n weather --tail 100", "/home/alex/infra", devbox, 0, 0.9),
        (47, "kubeclt get pods -n weather", "/home/alex/infra", devbox, 127, 0.01),
        (47.5, "kubectl get pods -n weather", "/home/alex/infra", devbox, 0, 0.7),
        (52, "ssh devbox", code, mac, 0, 720),
        (70, "npm run dev", f"{code}/dashboard", mac, 130, 3400),
        (128, "npm install", f"{code}/dashboard", mac, 0, 14.2),
        (131, "git switch -c chart-resize", f"{code}/dashboard", mac, 0, 0.1),
        (150, "restic backup /etc /home/pi --tag nightly", "/home/pi", pi, 0, 96),
        (151, "vcgencmd measure_temp", "/home/pi", pi, 0, 0.02),
        (153, "sudo apt update && sudo apt upgrade -y", "/home/pi", pi, 0, 212),
        (190, "brew upgrade", str(home), mac, 0, 88),
        (240, "terraform plan -out plan.tfplan", "/home/alex/infra/terraform", devbox, 0, 41),
        (243, "terraform init -upgrade", "/home/alex/infra/terraform", devbox, 0, 12),
        (300, "gh pr checks 412 --watch", f"{code}/weather-api", mac, 0, 380),
        (306, "gh pr create --fill", f"{code}/weather-api", mac, 0, 3.2),
        (310, "just fmt", f"{code}/weather-api", mac, 0, 1.1),
    ]
    filler = [
        ("git status", f"{code}/weather-api", mac),
        ("git diff", f"{code}/weather-api", mac),
        ("cargo build", f"{code}/weather-api", mac),
        ("cargo test", f"{code}/weather-api", mac),
        ("nvim src/client.rs", f"{code}/weather-api", mac),
        ("ls -la", code, mac),
        ("npm test", f"{code}/dashboard", mac),
        ("npm run lint", f"{code}/dashboard", mac),
        ("git pull --rebase", f"{code}/dashboard", mac),
        ("kubectl get pods -A", "/home/alex/infra", devbox),
        ("k9s", "/home/alex/infra", devbox),
        ("docker ps", "/home/alex", devbox),
        ("htop", "/home/pi", pi),
        ("df -h", "/home/pi", pi),
    ]
    sessions = [str(uuid.UUID(int=RANDOM.getrandbits(128))) for _ in range(40)]
    rows = []
    for minutes, command, cwd, host, exit_code, seconds in recent:
        rows.append((minutes, command, cwd, host, exit_code, seconds))
    for _ in range(2_360):
        command, cwd, host = RANDOM.choice(filler)
        exit_code = 1 if RANDOM.random() < 0.06 else 0
        rows.append((RANDOM.uniform(320, 60 * 24 * 60), command, cwd, host, exit_code, RANDOM.uniform(0.02, 30)))

    db = sqlite3.connect(path)
    db.execute(
        """CREATE TABLE history (
            id TEXT PRIMARY KEY, timestamp INTEGER NOT NULL, duration INTEGER NOT NULL,
            exit INTEGER NOT NULL, command TEXT NOT NULL, cwd TEXT NOT NULL,
            session TEXT NOT NULL, hostname TEXT NOT NULL, deleted_at INTEGER)"""
    )
    for minutes, command, cwd, host, exit_code, seconds in rows:
        started = NOW - timedelta(minutes=minutes)
        failed_helm = command.startswith("helm") and exit_code == 1
        entry_id = SELECTED_COMMAND if failed_helm else uuid.UUID(int=RANDOM.getrandbits(128)).hex
        db.execute(
            "INSERT INTO history VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULL)",
            (entry_id, nanos(started), int(seconds * 1e9), exit_code, command, cwd,
             RANDOM.choice(sessions), host),
        )
    db.commit()
    db.close()


def text(value):
    return {"Text": value}


def thinking(tokens):
    return {"ReasoningSummary": {"tokens": tokens}}


def tool(call, name, **arguments):
    return {"ToolUse": {"id": call, "name": name, "input": arguments}}


def result(call, output, error=False):
    return {"ToolResult": {"call": call, "output": output, "error": error}}


def patch(call, path, old_start, lines):
    removed = sum(line.startswith("-") for line in lines)
    added = sum(line.startswith("+") for line in lines)
    context = len(lines) - removed - added
    hunk = {
        "old_start": old_start, "old_lines": context + removed,
        "new_start": old_start, "new_lines": context + added, "lines": lines,
    }
    return {"Patch": {"call": call, "files": [
        {"path": path, "change": "Update", "moved_to": None, "hunks": [hunk]}]}}


def featured_transcript():
    client = "/Users/alex/code/weather-api/src/client.rs"
    return [
        ("User", [text(
            "The weather client gives up as soon as the upstream API answers 503. "
            "Add retries with exponential backoff, and keep `cargo test` green.")]),
        ("Assistant", [thinking(214), text("I'll read the client first."),
                       tool("t1", "Read", file_path=client)]),
        ("User", [result("t1", "\n".join([
            " 1  use std::time::Duration;",
            " 2  use reqwest::{Client, StatusCode};",
            " 3",
            "11      pub async fn forecast(&self, station: &str) -> Result<Forecast, Error> {",
            "12          let url = format!(\"{}/stations/{station}/forecast\", self.base_url);",
            "13          let response = self.http.get(&url).send().await?;",
            "14          match response.status() {",
            "15              StatusCode::OK => Ok(response.json().await?),",
            "16              status => Err(Error::Upstream(status)),",
            "17          }",
            "18      }"]))]),
        ("Assistant", [thinking(486), text(
            "Each request is sent once. I'll retry 502, 503 and 504 with exponential backoff "
            "and jitter, at most four times."),
            tool("t2", "Edit", file_path=client,
                 old_string="let response = self.http.get(&url).send().await?;",
                 new_string="let response = self.send_with_retries(&url).await?;")]),
        ("User", [result("t2", f"The file {client} has been updated.")]),
        ("Tool", [patch("t2", client, 13, [
            "         let url = format!(\"{}/stations/{station}/forecast\", self.base_url);",
            "-        let response = self.http.get(&url).send().await?;",
            "+        let response = self.send_with_retries(&url).await?;",
            "         match response.status() {"])]),
        ("Assistant", [tool("t3", "Bash", command="cargo test", description="Run the tests")]),
        ("User", [result("t3", "\n".join([
            "running 18 tests",
            "test client::tests::retries_on_503 ... FAILED",
            "",
            "---- client::tests::retries_on_503 stdout ----",
            "assertion `left == right` failed",
            "  left: 1",
            " right: 3",
            "",
            "test result: FAILED. 17 passed; 1 failed"]), error=True)]),
        ("Assistant", [thinking(302), text(
            "The mock server answers before the first delay ends, so the test sees one request. "
            "I'll pause Tokio's clock in the test."),
            tool("t4", "Edit", file_path="/Users/alex/code/weather-api/tests/client.rs",
                 old_string="#[tokio::test]", new_string="#[tokio::test(start_paused = true)]")]),
        ("User", [result("t4", "The file has been updated.")]),
        ("Assistant", [tool("t5", "Bash", command="cargo test", description="Run the tests")]),
        ("User", [result("t5", "running 18 tests\n...\ntest result: ok. 18 passed; 0 failed")]),
        ("Assistant", [text("\n".join([
            "The client now retries upstream failures with backoff.",
            "",
            "## What changed",
            "",
            "- `WeatherClient::forecast` retries **502, 503 and 504**, at most four times.",
            "- The delay doubles from 200 ms, with 20 % jitter.",
            "- `retries_on_503` runs on a paused Tokio clock, so it takes 3 ms.",
            "",
            "| Attempt | Delay |",
            "|---|---|",
            "| 1 | 200 ms |",
            "| 2 | 400 ms |",
            "| 3 | 800 ms |",
            "",
            "`cargo test`: 18 passed."]))]),
    ]


def write_threads(path, home):
    code = f"{home}/code"
    local = hyphenate(LOCAL_HOST)
    # (session id, harness, title, directory, host, hours ago, messages, model, parent).
    threads = [
        (FEATURED, 1, "Add retries with backoff to the weather client", f"{code}/weather-api",
         local, 0.2, 86, "claude-opus-5-5", None),
        ("agent-a41f", 1, "Find the tests that use the mock server", f"{code}/weather-api",
         local, 0.3, 12, "claude-haiku-5-5", FEATURED),
        ("8d3e1b20-4f6a-4c2e-a7d9-1e5b3c8f0a42", 1, "Why does the dashboard chart flicker on resize?",
         f"{code}/dashboard", local, 3, 142, "claude-sonnet-5-5", None),
        ("ses_7Kq2mN8vR4", 4, "Write a migration for the stations table", f"{code}/weather-api",
         local, 9, 37, "qwen3-coder:30b", None),
        ("2a9c4e61-7b3d-4f18-9e2a-6c0d8b5f1e93", 1, "Move the ingress to the Gateway API",
         "/home/alex/infra", OTHER_HOST, 20, 311, "claude-opus-5-5", None),
        ("c41b7e93-0d2a-4b6c-8f15-3e9a7d2c6b04", 1, "Explain the flaky snapshot test in CI",
         f"{code}/dashboard", local, 27, 64, "claude-sonnet-5-5", None),
        ("6e8f0a2b-1c3d-4e5f-9a7b-8c6d4e2f0a13", 1, "Tune the MQTT reconnect backoff on the Pi",
         "/home/pi/sensors", OTHER_HOST, 49, 95, "claude-sonnet-5-5", None),
        ("f2d4b6a8-9c1e-4a3b-8d5f-7e9c1b3a5d27", 1, "Set up Renovate for the monorepo", code,
         local, 70, 48, "claude-sonnet-5-5", None),
        ("0e1d2c3b-4a59-4687-b6c5-d4e3f2a1b098", 1, "Profile the memory use of the tile server",
         "/home/alex/tiles", OTHER_HOST, 96, 223, "claude-opus-5-5", None),
        ("ses_3Hf9pL2wX6", 4, "Add dark mode to the settings page", f"{code}/dashboard",
         local, 120, 58, "qwen3-coder:30b", None),
        ("9b8a7c6d-5e4f-4321-a0b9-c8d7e6f5a4b3", 1, "Back up the Raspberry Pi with restic",
         "/home/pi", OTHER_HOST, 150, 41, "claude-sonnet-5-5", None),
        ("3c5e7a9b-2d4f-4618-8a0c-1e3f5b7d9a26", 1, "Draft the release notes for 2.3", code,
         local, 170, 22, "claude-sonnet-5-5", None),
        ("7a1b2c3d-4e5f-4a6b-9c8d-0e1f2a3b4c5d", 1, "Rename the forecast module to outlook",
         f"{code}/weather-api", local, 220, 76, "claude-opus-5-5", None),
    ]
    db = sqlite3.connect(path)
    db.executescript(
        """CREATE TABLE sessions (
            id INTEGER PRIMARY KEY, harness INTEGER NOT NULL, session_id TEXT NOT NULL,
            parent_kind INTEGER, parent_session_id TEXT, cwd TEXT, git_branch TEXT, model TEXT,
            host_id TEXT, started_at INTEGER NOT NULL, updated_at INTEGER NOT NULL,
            message_count INTEGER NOT NULL DEFAULT 0, usage_input INTEGER NOT NULL DEFAULT 0,
            usage_output INTEGER NOT NULL DEFAULT 0, usage_cache_read INTEGER NOT NULL DEFAULT 0,
            usage_cache_write INTEGER NOT NULL DEFAULT 0, title TEXT, preview TEXT);
        CREATE TABLE interned (id INTEGER PRIMARY KEY, value TEXT NOT NULL UNIQUE);
        CREATE TABLE messages (
            seq INTEGER PRIMARY KEY, session INTEGER NOT NULL, timestamp INTEGER NOT NULL,
            role INTEGER NOT NULL, content TEXT NOT NULL, content_z BLOB);
        CREATE VIRTUAL TABLE messages_fts USING fts5(title, body, content = '');"""
    )
    roles = {"User": 1, "Assistant": 2, "Tool": 3}
    for name, role_id in roles.items():
        db.execute("INSERT INTO interned VALUES (?, ?)", (role_id, json.dumps(name)))

    seq = 0
    for row_id, (session, harness, title, cwd, host, hours, count, model, parent) in enumerate(threads, 1):
        updated = NOW - timedelta(hours=hours)
        started = updated - timedelta(minutes=RANDOM.randint(20, 240))
        if session == FEATURED:
            transcript = featured_transcript()
        else:
            transcript = [("User", [text(f"{title}.")]),
                          ("Assistant", [text("I'll start by looking at the code.")])]
        preview = transcript[0][1][0]["Text"]
        db.execute(
            """INSERT INTO sessions (id, harness, session_id, parent_kind, parent_session_id, cwd,
               git_branch, model, host_id, started_at, updated_at, message_count, usage_input,
               usage_output, usage_cache_read, usage_cache_write, title, preview)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (row_id, harness, session, 0 if parent else None, parent, cwd,
             "retry-backoff" if session == FEATURED else "main", model, host,
             millis(started), millis(updated), count, count * 9, count * 410,
             count * 52_000, count * 3_100, title, preview),
        )
        moment = started
        for role, blocks in transcript:
            seq += 1
            moment += timedelta(seconds=RANDOM.randint(4, 40))
            db.execute(
                "INSERT INTO messages VALUES (?, ?, ?, ?, ?, NULL)",
                (seq, row_id, millis(moment), roles[role], json.dumps(blocks)),
            )
            body = " ".join(block["Text"] for block in blocks if "Text" in block)
            if body:
                db.execute("INSERT INTO messages_fts (rowid, title, body) VALUES (?, '', ?)",
                           (seq, body))
    db.commit()
    db.close()


def write_settings(home, scene):
    """The state Aguin restores at start: the tab, the selection and the window size."""
    history = f'(selected:Some(\\"{SELECTED_COMMAND}\\"))'
    query = "backoff" if scene == "search" else ""
    threads = f'(query:\\"{query}\\",selected:Some(\\"{FEATURED}\\"))'
    tab = "History" if scene == "history" else "Threads"
    app = f"(tab:{tab},history:{history},threads:{threads})"
    window = ("(normal_geometry:(outer_position_pixels:Some((x:160.0,y:120.0)),scale_factor:2.0,"
              "inner_size_points:(x:1280.0,y:900.0)),fullscreen:false,maximized:false)")
    folder = home / "Library/Application Support/aguin"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "app.ron").write_text(f'{{\n    "app": "{app}",\n    "window": "{window}",\n}}\n')


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("home", type=Path)
    parser.add_argument("--scene", choices=["history", "threads", "search"], default="history")
    arguments = parser.parse_args()
    home = arguments.home.resolve()
    data = home / ".local/share/atuin"
    data.mkdir(parents=True, exist_ok=True)
    for name in ("history.db", "threads.db"):
        (data / name).unlink(missing_ok=True)
    write_history(data / "history.db", home)
    write_threads(data / "threads.db", home)
    (data / "host_id").write_text(LOCAL_HOST)
    write_settings(home, arguments.scene)


if __name__ == "__main__":
    main()
