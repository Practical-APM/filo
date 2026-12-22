-- Optional durable Supabase Postgres schema for Vercel deployment.
-- Zero file names, folder paths, queries, transcripts, or IP addresses are stored.

create table if not exists filo_telemetry_events (
  id bigint generated always as identity primary key,
  "tsHour" text not null,
  "installId" text not null,
  "appVersion" text not null,
  os text not null,
  "osMajor" text not null,
  arch text not null,
  kind text not null,
  trigger text not null,
  "micKind" text not null,
  "noiseMode" text not null,
  "wakeBucket" text not null,
  "searchBucket" text not null,
  "voiceBucket" text not null,
  "durationBucket" text not null,
  "resultBucket" text not null,
  "selectedRank" int not null default 0,
  "exitAction" text not null,
  "stagedCount" int not null default 0,
  "hadOcrHit" boolean not null default false,
  "hadCellHit" boolean not null default false,
  "voiceOutcome" text not null,
  "mcpConnectedCount" int not null default 0,
  "mcpCallsCount" int not null default 0,
  "receivedAtUtc" timestamptz not null default now()
);

create table if not exists filo_feedback_items (
  id uuid primary key,
  "referenceId" text not null,
  "createdAtUtc" timestamptz not null default now(),
  source text not null,
  "symptomId" text not null,
  "categoryLabel" text not null,
  note text not null,
  platform text not null,
  "appVersion" text not null,
  page text not null,
  "safeDiagnostics" jsonb not null default '{}'::jsonb,
  status text not null default 'new',
  "pmNote" text not null default ''
);

create table if not exists filo_benchmark_runs (
  id uuid primary key,
  "createdAtUtc" timestamptz not null default now(),
  platform text not null,
  os text not null,
  cpu text not null,
  "ramGb" int not null default 0,
  metrics jsonb not null default '[]'::jsonb
);
