class Person {
  const Person(
    this.name,
    this.mark,
    this.role,
    this.detail,
    this.source,
    this.relation,
    this.connection,
  );
  final String name, mark, role, detail, connection;
  final int source, relation;
}

class Moment {
  const Moment(this.chapter, this.title, this.detail, this.passage);
  final int chapter;
  final String title, detail, passage;
}

class Recording {
  const Recording(this.title, this.byline, this.summary, this.minutes);
  final String title, byline, summary;
  final List<int> minutes;
}

const chapters = [
  'First light',
  'The harbour map',
  'Low water',
  'The promise',
  'Night watch',
  'At the gate',
  'The crossing',
];
const durations = [24, 28, 25, 33, 22, 30, 30];
const recentBooks = [0, 1, 7, 8, 9, 4, 5, 6, 3, 2, 10, 11, 12];
const people = [
  Person(
    'Mara',
    'compass',
    'The mapmaker’s daughter',
    'She can read the river like a clock. Now she’s counting the hours until the gate closes.',
    2,
    2,
    'Her mother taught her to read tides.',
  ),
  Person(
    'Jory',
    'arch',
    'The gatekeeper',
    'He stays at the river gate long after his watch ends. That small choice earns Mara’s trust.',
    1,
    0,
    'She leaves the key in his care.',
  ),
  Person(
    'Elin',
    'map',
    'Mara’s mother',
    'She taught Mara how to tell time by the lines on the harbour map. Her lesson matters as the river rises.',
    0,
    0,
    'Her daughter uses the map at the gate.',
  ),
];
const moments = [
  Moment(
    2,
    'A map that tells time',
    'Elin shows Mara how to read the tide lines on an old harbour map.',
    'Her mother spread out the map on the kitchen table. “One hour for each line,” she said. “Count them and you’ll know when the gate will close.”',
  ),
  Moment(
    6,
    'A promise kept',
    'The bell rang an hour ago. Jory could have gone home, but he’s still waiting for Mara.',
    'Jory was still at the gate. He had stayed long past his watch, though no one had asked him to.',
  ),
  Moment(
    7,
    'The handoff',
    'Mara leaves the gate key with Jory. With the river rising, she turns back to her mother’s map.',
    'Jory closed his hand around the key. The river was already rising. Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
  ),
];
const recordings = [
  Recording(
    'Salt & Stars',
    'Read by Etta Bell',
    'A lighthouse keeper sets out across the bay with an old chart and one night to reach the other shore.',
    [47, 62, 51],
  ),
  Recording(
    'Flight Path',
    'Read by Lena Moss',
    'A pilot retraces the route of a forgotten expedition through the mountains.',
    [65, 39, 54],
  ),
  Recording(
    'A Quiet North',
    'Read by James Holt',
    'In a remote cabin, a winter spent recording birdsong becomes an unexpected lesson in stillness.',
    [38, 46, 42],
  ),
  Recording(
    'Deep Cuts',
    'Culture   ·   32 min',
    'Musicians revisit the overlooked tracks that changed how they listen.',
    [32, 28, 34],
  ),
  Recording(
    'After Hours',
    'Stories   ·   46 min',
    'Stories from people whose working day starts after the city goes to sleep.',
    [46, 52, 39],
  ),
  Recording(
    'Orbit',
    'Science   ·   24 min',
    'A field guide to the night sky, one discovery at a time.',
    [24, 30, 27],
  ),
];
