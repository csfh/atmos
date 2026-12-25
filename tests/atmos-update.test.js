const { load, assertEqual } = require("./harness");

const atmosUp = load("services/AtmosUpdate.js");
assertEqual(
  atmosUp.parseCheckOutput(
    "status behind\nchannel stable\nlocal abcdef0\nremote abcdef1\nshort abcdef0\n",
  ).status,
  "behind",
  "parseCheckOutput behind",
);
assertEqual(
  atmosUp.parseCheckOutput("status behind\nchannel stable\n").channel,
  "stable",
  "parseCheckOutput channel",
);
assertEqual(
  atmosUp.parseCheckOutput("status current\nshort abcdef0\n").status,
  "current",
  "parseCheckOutput current",
);
assertEqual(atmosUp.parseChannel("stable"), "stable", "parseChannel accepts stable");
assertEqual(atmosUp.parseChannel("alpha"), "stable", "parseChannel reads legacy alpha as stable");
assertEqual(atmosUp.parseChannel("main"), "", "parseChannel rejects main");
assertEqual(atmosUp.parseSha("--help"), "", "parseSha rejects a flag");
assertEqual(
  atmosUp.parseCheckOutput("status behind\nsummary rm -rf /\n").summary,
  "A newer Atmos is on stable.",
  "parseCheckOutput drops a junk summary",
);
assertEqual(atmosUp.parseSha("AbCdEf01"), "abcdef01", "parseSha lowercases a hex sha");
assertEqual(atmosUp.parseSha("xyz"), "", "parseSha rejects non-hex");
const fetchFailed = atmosUp.parseCheckOutput(
  "status fetch-failed\nlocal deadbeef\nremote cafebabe\nshort dead\n",
);
assertEqual(fetchFailed.status, "fetch-failed", "parseCheckOutput fetch-failed");
assertEqual(fetchFailed.local, "deadbeef", "parseCheckOutput reads local sha");
assertEqual(fetchFailed.remote, "cafebabe", "parseCheckOutput reads remote sha");
assertEqual(fetchFailed.short, "dead", "parseCheckOutput reads short sha");
assertEqual(
  fetchFailed.summary,
  "Could not fetch the stable branch.",
  "parseCheckOutput default fetch-failed summary",
);
assertEqual(
  atmosUp.parseCheckOutput("status current\n").summary,
  "Atmos is up to date.",
  "parseCheckOutput default current summary",
);
assertEqual(
  atmosUp.parseCheckOutput("status weird\n").status,
  "unknown",
  "parseCheckOutput rejects an unknown status",
);
assertEqual(
  atmosUp.parseCheckOutput("status behind\nnext 0.5.0\nsummary Atmos 0.5.0 is a new app.\n").next,
  "0.5.0",
  "parseCheckOutput reads the next Atmos",
);
assertEqual(
  atmosUp.parseCheckOutput("status behind\nnext <b>9\n").next,
  "",
  "parseCheckOutput drops a version that is none",
);
