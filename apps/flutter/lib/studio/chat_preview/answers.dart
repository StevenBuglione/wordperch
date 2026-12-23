import '../../data/api.dart';
import '../sample_chapter.dart';

typedef ScriptedAnswer = ({
  List<String> steps,
  String body,
  String? cited,
  List<String> next,
});

ScriptedAnswer scriptedAnswer(String question, Json? book) {
  final words = question.toLowerCase();
  final title = book?['title'] as String?;
  final gate = book?['id'] == 'test';
  bool asks(List<String> clues) => clues.any(words.contains);
  if (asks(['catch me up', 'recap', 'story so far'])) {
    return gate
        ? (
            steps: ['Reading chapter 1'],
            body:
                'Mara, a mapmaker’s daughter, goes down to the last crossing before high tide with her mother’s iron key. Two things are wrong when she gets there.\n\n- **The river is wider.** The little bridge she has drawn from memory for years has gone.\n- **There are two maps.** Jory, who keeps the ferry steps, says one was drawn for the pilot and one for the keeper.\n\nUnder the landing they find a door with a keyhole that fits. The light across the river goes out just before she turns the key.',
            cited: riverLine,
            next: ['Which map does Mara have?', 'What is the door for?'],
          )
        : (
            steps: ['Reading up to your place'],
            body:
                'So far, ${title ?? 'the book'} has set up its main question and the people who will have to answer it. The narrator trusts what they remember more than what they see, and the last few pages have started to test that.\n\nThe thread to hold on to is the promise made in the first scene. It hasn’t come back yet.',
            cited: null,
            next: ['What was the promise?'],
          );
  }
  if (asks(['who’s who', "who's who", 'who is', 'people'])) {
    return (
      steps: ['Checking the people so far'],
      body: gate
          ? '**Mara** draws the coast from memory and carries her mother’s key.\n\n**Jory** looks after the ferry steps. He knows about the second map, and he isn’t surprised that the bridge has gone.\n\n**Mara’s mother** hasn’t appeared. We know her from the compass rose she always drew in the corner of a map, which is missing from this one.'
          : 'Only two people matter at your place in the book: the narrator, and the friend who keeps correcting them. Everyone else has been mentioned once.',
      cited: gate ? ferryLine : null,
      next: const [],
    );
  }
  if (asks(['quiz'])) {
    return (
      steps: ['Reading up to your place'],
      body: gate
          ? 'First question.\n\nJory says the box held two sheets. Who was each one drawn for?'
          : 'First question.\n\nWhat does the narrator notice first when they arrive, and why does it worry them?',
      cited: null,
      next: const ['I don’t know, tell me'],
    );
  }
  if (gate && asks(['pilot'])) {
    return (
      steps: ['Checking your answer'],
      body:
          'That’s right.\n\nJory found two sheets in the box, one for each of them. He hasn’t said which one Mara is holding.\n\nNext question. What is missing from the river that her map still shows?',
      cited: null,
      next: const [],
    );
  }
  if (asks(['map', 'bridge', 'river'])) {
    return (
      steps: ['Searching the book', 'Reading chapter 1'],
      body: gate
          ? 'Because it’s the first thing in the story that can be wrong.\n\nMara has drawn this coast so often that the curves feel like her own handwriting. When the bridge isn’t where the map says, she has to choose between what she was taught and what is in front of her. The blank square in the corner, where her mother’s compass rose should be, suggests somebody made that choice before her.'
          : 'It’s used as a promise that places stay the same, and the story keeps breaking that promise in small ways. Watch what is missing from it, more than what is drawn.',
      cited: gate ? riverLine : null,
      next: const ['Who made the second map?'],
    );
  }
  if (book == null) {
    return (
      steps: ['Looking through your library'],
      body:
          'You’ve been finishing short, atmospheric books quickly and slowing down in the long ones, so I’d go with **Orchard at Low Tide**. It’s under four hours, and it has the same kind of narrator you liked in The River Gate.\n\nIf you want something bigger, *The Last Light* is the one to save for a weekend.',
      cited: null,
      next: const [],
    );
  }
  return (
    steps: ['Reading up to your place'],
    body: gate
        ? 'There’s a hint in the way Jory answers. He says “I thought you did”, as if the other map was always meant to be hers.\n\nThe book hasn’t confirmed it at your place, so I’ll leave it there. It’s worth noticing who looks surprised in the next scene, and who doesn’t.'
        : 'The book hasn’t answered that at your place. What it has done is repeat the question twice in different words, which usually means it’s coming.',
    cited: gate ? keyLine : null,
    next: const [],
  );
}
