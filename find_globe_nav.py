import json

with open(r"C:\Users\sangoku\.gemini\antigravity\brain\b8543a5c-aa72-46e8-ad38-2ab6befdbabd\.system_generated\logs\transcript.jsonl", "r", encoding="utf-8") as f:
    for line in f:
        try:
            d = json.loads(line)
            content = str(d.get("content", ""))
            calls = d.get("tool_calls", [])
            for c in calls:
                cmd = c.get("args", {}).get("CommandLine", "")
                if "screencap" in cmd or "tv_globe" in cmd or "23" in cmd or "DPAD" in cmd:
                    print(cmd[:120])
        except Exception:
            pass
