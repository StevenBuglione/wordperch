import '../data/api.dart';

const focusPassage =
    'The map told an extraordinary story. Conversation faded as the fog lifted. '
    'Responsibility for the crossing was hers now. Unexpectedly, the lighthouse '
    'flashed again across the water. The signal was unmistakable. '
    'Mara took a deep breath and followed the old path down to the ferry.';

String sampleChapter(String chapter, String line) =>
    '''$chapter

$line The old iron key was still cold. Mara held it close as she walked down the path to the water. A single lamp moved between the windows of the house on the far bank.

She had drawn the coastline from memory so many times that the curves felt like handwriting. $riverLine

$ferryLine For a moment the only sound was the water moving under the boards.

“I thought you did.”

She unfolded the paper across her knees. In the corner where her mother always drew a compass rose there was a small square of clean white paper. The rest of the map had yellowed in the sun.

Jory sat down beside Mara and held out a thumb dark with ink. “There were two sheets in the box. One for the pilot and one for the keeper.”

“Which am I?”

He pushed the brass catch on the lamp and turned the wick down until they could see the other shore. A narrow stripe of pale stone marked the bank just above the water.

The ferry had once come every hour. Children on their way to school would run the last part of the path to hear the bell. Now the rope lay in a heap at the foot of the steps, sewn to the boards by a fine net of dried weeds.

Mara put a finger on the stripe of stone. Each time a wave broke over it a little more of the white was lost. She began to count again, this time under her breath.

A knock came from below. Then a second.

Jory knelt and put his ear to a gap in the boards. He waved her closer. Down there, in the cool space under the steps, something was moving steadily against the current.

“Give me the lamp.”

The light caught on a brass ring. It was fixed to a door so neatly fitted into the landing that she had crossed it twice without seeing it. At its centre was a shallow depression, long and narrow, with three small teeth at one end.

Mara took the key from her pocket. She could almost hear her mother telling her to wait until the water reached the last mark.

Across the river, the light went out.

She waited. The water washed over the white stone and drew back, leaving a finger of it bare. A gull landed on the old post and shook its wings.

When the next wave came, the stone did not reappear.

Mara slipped the key into place. The iron warmed almost at once and the wood beneath her feet gave a small shudder. Far off, in the direction of the missing bridge, a bell rang once.

The map lifted at one corner. A line of blue ink was spreading across the paper, tracing a path she had never drawn.

Mara held the lamp low. The path ended at her feet.
''';

const stoppedPassage =
    'Jory sat down beside Mara and held out a thumb dark with ink. “There were two sheets in the box. One for the pilot and one for the keeper.”';

const riverLine =
    'Only the river had changed. It was wider now, and the little bridge had gone.';
const ferryLine =
    '“Who has the other map?” Mara asked. Jory looked up from the ferry steps.';
const keyLine =
    'The old iron key was still cold. Mara held it close as she walked down the path to the water.';
const lampLine =
    'A single lamp moved between the windows of the house on the far bank.';

Json samplePassage(String line, String quote) {
  final text = sampleChapter('The crossing', line);
  final start = text.indexOf(quote);
  if (start < 0) throw StateError('The sample passage has changed.');
  return {
    'chapter': 1,
    'href': 'a',
    'start': start,
    'end': start + quote.length,
    'quote': quote,
    'names': [
      for (final name in ['Mara', 'Jory'])
        if (quote.contains(name)) name,
    ],
  };
}
