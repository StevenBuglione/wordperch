enum PageShade {
  light,
  dark,
  match;

  static PageShade? parse(String? raw) =>
      values.where((shade) => shade.name == raw).firstOrNull;
}

typedef PageColors = ({int paper, int ink, int accent});

enum PageTheme {
  perch(
    light: (paper: 0xfaf8f4, ink: 0x1e1d1b, accent: 0xb02339),
    dark: (paper: 0x161514, ink: 0xede8e0, accent: 0xff897d),
  ),
  mist(
    light: (paper: 0xe6e6e9, ink: 0x3a3a3f, accent: 0xa3283b),
    dark: (paper: 0x1f1f21, ink: 0xd9d6d0, accent: 0xff9284),
  ),
  parchment(
    light: (paper: 0xf2e8d5, ink: 0x4b3a2a, accent: 0x974119),
    dark: (paper: 0x2a2119, ink: 0xe9d9bf, accent: 0xebaa67),
  ),
  moss(
    light: (paper: 0xe2ebdc, ink: 0x24362a, accent: 0x9a3f1c),
    dark: (paper: 0x152019, ink: 0xd2e0d2, accent: 0xf0b46c),
    spacing: 1.06,
  ),
  ink(
    light: (paper: 0xffffff, ink: 0x000000, accent: 0xb02339),
    dark: (paper: 0x000000, ink: 0xffffff, accent: 0xff897d),
    font: 'inter',
    bold: true,
  ),
  harbor(
    light: (paper: 0xe6edf6, ink: 0x1b2b42, accent: 0x0b57a4),
    dark: (paper: 0x0b1529, ink: 0xdae4f7, accent: 0x89bbff),
    font: 'inter',
  );

  const PageTheme({
    required this.light,
    required this.dark,
    this.font = 'newsreader',
    this.bold = false,
    this.spacing = 1,
  });
  final PageColors light, dark;
  final String font;
  final bool bold;
  final double spacing;

  PageColors colors({required bool light}) => light ? this.light : dark;

  static const _earlier = <String, (PageTheme, PageShade)>{
    'night': (perch, PageShade.dark),
    'paper': (perch, PageShade.light),
    'graphite': (mist, PageShade.dark),
    'sepia': (parchment, PageShade.light),
  };

  static (PageTheme, PageShade?) read(String? stored) =>
      _earlier[stored] ??
      (
        values.where((theme) => theme.name == stored).firstOrNull ?? perch,
        null,
      );

  static String? earlierName(PageTheme theme, {required bool light}) {
    final shade = light ? PageShade.light : PageShade.dark;
    for (final MapEntry(:key, :value) in _earlier.entries) {
      if (value == (theme, shade)) return key;
    }
    return null;
  }

  static const adjustments = {
    'font',
    'bold',
    'spacing',
    'letters',
    'words',
    'margins',
    'justify',
    'paragraphs',
    'indent',
    'dropCaps',
    'hyphens',
  };
}

class SizeSteps {
  const SizeSteps(this.stops);
  final List<double> stops;

  static const page = SizeSteps([
    .6,
    .7,
    .8,
    .9,
    1,
    1.1,
    1.2,
    1.35,
    1.5,
    1.65,
    1.8,
    2,
  ]);
  static const word = SizeSteps([.65, .75, .85, 1, 1.15, 1.3, 1.45, 1.6]);
  static const _near = .001;

  double? larger(double now) =>
      stops.where((stop) => stop > now + _near).firstOrNull;
  double? smaller(double now) =>
      stops.where((stop) => stop < now - _near).lastOrNull;
  int filled(double now) =>
      stops.where((stop) => stop <= now + _near).length.clamp(1, stops.length);
}
