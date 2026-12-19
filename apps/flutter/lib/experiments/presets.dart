import '../presets.dart';

export '../presets.dart';

extension SceneDisplay on Display {
  Display forScene(Scene s) => couch && s == Scene.blank ? Display.phone : this;
}

enum Scene {
  home('Home', 'Open Details or choose another cover.'),
  details('Book details', 'Choose a chapter or resume at the crossing.'),
  reader('Focus reader', 'Change reading speed and press Play.'),
  playing('Playing', 'Tap the page or press Space to pause.'),
  ask('Ask', 'Change context, try a voice sample or ask about Jory.'),
  answer('Cited answer', 'Read the source or save the answer as a note.'),
  notes('Notebook', 'Browse the journal or start a new note.'),
  blank('New note', 'Type a title and a few lines. Insert a passage.');

  const Scene(this.label, this.hint);
  final String label, hint;
}
