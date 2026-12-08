import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'

const cases = {
  'America/New_York': {
    '2026-03-08T02:30': [],
    '2026-11-01T01:30': ['2026-11-01T05:30:00Z', '2026-11-01T06:30:00Z'],
    '2026-11-01T02:30': ['2026-11-01T07:30:00Z'],
  },
  'Australia/Lord_Howe': {
    '2026-04-05T01:45': ['2026-04-04T14:45:00Z', '2026-04-04T15:15:00Z'],
    '2026-10-04T02:15': [],
  },
}
const helper = new URL('../../apps/web/study-schedule-time.ts', import.meta.url).href
for (const [zone, tests] of Object.entries(cases)) {
  const source = `import { studyScheduleInstants } from ${JSON.stringify(helper)}
    console.log(JSON.stringify(${JSON.stringify(Object.keys(tests))}.map(studyScheduleInstants)))`
  const actual = JSON.parse(execFileSync(process.execPath, ['--input-type=module', '-e', source], {
    env: {...process.env, TZ: zone}, encoding: 'utf8',
  }))
  assert.deepEqual(actual, Object.values(tests).map(times => times.map(iso => Date.parse(iso) / 1000)), zone)
}
console.log('Study schedule times verified one-hour and half-hour daylight-saving gaps and overlaps.')
