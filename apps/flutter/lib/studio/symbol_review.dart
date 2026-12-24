import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../reader/device_style.dart';
import '../ui/symbol_view.dart';
import 'view_directions.dart';

const readingSymbols = [
  WpSymbol.close,
  WpSymbol.bookmark,
  WpSymbol.bookmarkFilled,
  WpSymbol.viewFocus,
  WpSymbol.viewListen,
  WpSymbol.viewPage,
  WpSymbol.more,
  WpSymbol.ask,
  WpSymbol.talk,
  WpSymbol.xray,
  WpSymbol.contents,
  WpSymbol.find,
  WpSymbol.highlights,
  WpSymbol.highlighter,
  WpSymbol.textSize,
  WpSymbol.music,
  WpSymbol.notebook,
  WpSymbol.about,
  WpSymbol.backToPlace,
  WpSymbol.rewind,
  WpSymbol.play,
  WpSymbol.pause,
  WpSymbol.forward,
  WpSymbol.back15,
  WpSymbol.ahead15,
  WpSymbol.sentenceBack,
  WpSymbol.sentenceAhead,
  WpSymbol.speed,
  WpSymbol.sleepTimer,
  WpSymbol.voice,
  WpSymbol.readAloud,
  WpSymbol.pauseMarks,
  WpSymbol.brightness,
  WpSymbol.light,
  WpSymbol.dark,
  WpSymbol.match,
  WpSymbol.turnSlide,
  WpSymbol.turnCurl,
  WpSymbol.turnFade,
  WpSymbol.turnScroll,
  WpSymbol.customize,
  WpSymbol.share,
  WpSymbol.download,
  WpSymbol.delete,
  WpSymbol.edit,
  WpSymbol.copy,
  WpSymbol.check,
  WpSymbol.chevronLeft,
  WpSymbol.chevronRight,
  WpSymbol.chevronDown,
];

const _words =
    'The tide had gone out further than Mara remembered, and the river gate '
    'stood open to the grey flats beyond. She counted the posts as her mother '
    'had taught her, one for each hour, and wrote the number on the back of '
    'the map. Nobody had crossed since the bell was taken down. The path was '
    'still there, a paler line in the mud, and the birds kept to either side '
    'of it as though it had been fenced. ';

class SymbolReview extends StatefulWidget {
  const SymbolReview(this.style, {this.step, super.key});
  final DeviceStyle style;
  final String? step;

  @override
  State<SymbolReview> createState() => _SymbolReviewState();
}

class _SymbolReviewState extends State<SymbolReview> {
  static const _views = [
    WpSymbol.viewPage,
    WpSymbol.viewListen,
    WpSymbol.viewFocus,
  ];
  bool _kept = false, _open = false, _playing = false;
  int _view = 0;

  @override
  Widget build(BuildContext context) {
    final tones = interfaceTones(context, widget.style);
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: readerTheme(tones),
      home: StyleScope(
        widget.style,
        child: AccessibleInterface(
          ToneScope(
            tones,
            child: Scaffold(
              body: Stack(
                fit: StackFit.expand,
                children: [
                  Padding(
                    padding: const EdgeInsets.fromLTRB(28, 58, 28, 0),
                    child: text(_words * 4, 20, book: true, height: 1.6),
                  ),
                  SafeArea(
                    child: switch (widget.step) {
                      'corners' => _corners(),
                      'trio' => const ViewDirections(),
                      'menu' => const Center(child: _MenuSample()),
                      _ => _sheet(),
                    },
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _sheet() => Padding(
    padding: const EdgeInsets.all(12),
    child: Wrap(
      spacing: 11,
      runSpacing: 14,
      children: [
        for (final symbol in readingSymbols)
          _circle(
            symbol.name,
            symbol,
            () {},
            color: symbol == WpSymbol.bookmarkFilled ? _red : null,
          ),
      ],
    ),
  );

  Widget _corners() => Padding(
    padding: const EdgeInsets.all(16),
    child: Stack(
      children: [
        Align(
          alignment: Alignment.topLeft,
          child: _circle('Close', WpSymbol.close, () {}),
        ),
        Align(
          alignment: Alignment.topRight,
          child: _circle(
            'Bookmark',
            _kept ? WpSymbol.bookmarkFilled : WpSymbol.bookmark,
            () => setState(() => _kept = !_kept),
            color: _kept ? _red : null,
          ),
        ),
        Align(
          alignment: Alignment.bottomLeft,
          child: _circle(
            'View',
            _views[_view],
            () => setState(() => _view = (_view + 1) % _views.length),
          ),
        ),
        Align(
          alignment: Alignment.bottomCenter,
          child: _circle(
            'Play',
            _playing ? WpSymbol.pause : WpSymbol.play,
            () => setState(() => _playing = !_playing),
          ),
        ),
        Align(
          alignment: Alignment.bottomRight,
          child: _circle(
            'More',
            _open ? WpSymbol.close : WpSymbol.more,
            () => setState(() => _open = !_open),
          ),
        ),
      ],
    ),
  );

  Widget _circle(
    String name,
    WpSymbol symbol,
    VoidCallback run, {
    Color? color,
  }) => GlassSurface(
    child: Press(
      name,
      run,
      SizedBox.square(
        dimension: 44,
        child: Center(child: SymbolView(symbol, color: color)),
      ),
    ),
  );
}

const _red = Color(0xffff3b30);

class _MenuSample extends StatelessWidget {
  const _MenuSample();
  static const _large = [
    (WpSymbol.ask, 'Ask'),
    (WpSymbol.talk, 'Talk'),
    (WpSymbol.xray, 'X-Ray'),
  ];
  static const _rows = [
    [
      (WpSymbol.contents, 'Contents'),
      (WpSymbol.find, 'Find in book'),
      (WpSymbol.highlights, 'Bookmarks & highlights'),
      (WpSymbol.textSize, 'Themes & Settings'),
    ],
    [
      (WpSymbol.readAloud, 'Read aloud'),
      (WpSymbol.pauseMarks, 'Pause at punctuation'),
      (WpSymbol.voice, 'Voice'),
      (WpSymbol.sleepTimer, 'Sleep timer'),
    ],
    [
      (WpSymbol.music, 'Music while you read'),
      (WpSymbol.notebook, 'Notebook'),
      (WpSymbol.about, 'About the book'),
    ],
  ];

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return GlassSurface(
      radius: 30,
      child: SizedBox(
        width: 288,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 14, horizontal: 20),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Row(
                children: [
                  for (final (symbol, name) in _large)
                    Expanded(
                      child: Column(
                        children: [
                          SymbolView(symbol, size: 28),
                          gap(6),
                          text(name, 13),
                        ],
                      ),
                    ),
                ],
              ),
              for (final group in _rows) ...[
                gap(10),
                ColoredBox(
                  color: ink.withValues(alpha: .14),
                  child: const SizedBox(height: .5, width: double.infinity),
                ),
                gap(4),
                for (final (symbol, name) in group)
                  SizedBox(
                    height: 42,
                    child: Row(
                      children: [
                        SymbolView(symbol),
                        const SizedBox(width: 14),
                        text(name, 17),
                      ],
                    ),
                  ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
