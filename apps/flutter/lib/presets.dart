// Keep the Dart tests and comparison host on exactly the same dimensions.
enum Display {
  phone('iPhone', 402, 874, 54, 34),
  small('Android phone', 360, 800, 28, 22),
  landscape('Phone landscape', 874, 402, 0, 21, 54),
  pad('iPad portrait', 834, 1194, 32, 20),
  tablet('iPad landscape', 1194, 834, 32, 20),
  android('Android tablet', 800, 1280, 26, 24),
  slate('Android landscape', 1280, 800, 26, 24),
  mini('Small landscape', 1024, 600, 24, 20),
  large('Large landscape', 1366, 1024, 32, 20),
  web('Web', 1440, 900),
  compact('Narrow web', 600, 760),
  tv('TV', 1920, 1080, 62, 62, 96);

  const Display(
    this.label,
    this.w,
    this.h, [
    this.top = 0,
    this.bottom = 0,
    this.side = 0,
  ]);
  final String label;
  final double w, h, top, bottom, side;
  bool get couch => this == tv;
  bool get mobile => this == phone || this == small || short;
  bool get short => this == landscape;
  bool get wide => w >= 1000;
  bool get split => w >= 800 && !short;
  double get header =>
      top +
      (couch
          ? 100
          : mobile
          ? 60
          : 76);
  double get inset => couch
      ? 108
      : wide
      ? w * .055
      : short
      ? 70
      : split
      ? 46
      : 22;
  double get footer => bottom + (mobile ? 64 : 0);
  Display forScene(Scene s) => couch && s == Scene.blank ? phone : this;
}

enum Scene {
  home('Home', 'home-dark', 'Open Details or choose another cover.'),
  details(
    'Book details',
    'detail-dark',
    'Choose a chapter or resume at the crossing.',
  ),
  reader('Focus reader', 'focus-dark', 'Change reading speed and press Play.'),
  playing('Playing', 'focus-playing', 'Tap the page or press Space to pause.'),
  ask('Ask', 'ask-00', 'Change context, try a voice sample or ask about Jory.'),
  answer(
    'Cited answer',
    'ask-06',
    'Read the source or save the answer as a note.',
  ),
  notes('Notebook', 'note-00', 'Browse the journal or start a new note.'),
  blank(
    'New note',
    'note-01',
    'Type a title and a few lines. Insert a passage.',
  );

  const Scene(this.label, this.image, this.hint);
  final String label, image, hint;
}
