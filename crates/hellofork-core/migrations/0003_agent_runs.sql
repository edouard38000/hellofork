-- Agent CLI runs in flight (ticket #54). The Agent runner records each live run's process (the leader of its
-- process group on Unix) and that process's start time when it starts the CLI, and drops the row when the run
-- ends. A row still here when the core opens its store belongs to a run HelloFork didn't live to end (a crash, a
-- force quit): the core ends that run before it marks its job "closed while this ran". The start time tells the
-- run from a later process that got the same pid, which is never killed.
CREATE TABLE agent_runs (
    pid         INTEGER PRIMARY KEY,
    started     INTEGER NOT NULL,
    recorded_at TEXT NOT NULL
);
