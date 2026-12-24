import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/shimmer.dart';
import '../front/books.dart';
import '../front/group_parts.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival_card.dart';
import 'cover_choice.dart';
import 'samples.dart';

enum Painting {
  ready,
  working,
  choosing,
  used,
  refused;

  bool get pictures => this == working || this == choosing;
}

const _high = 204.0;

class PaintPage extends StatefulWidget {
  const PaintPage(this.stage, {this.scroll, this.chosen = 0, super.key});
  final Painting stage;
  final int chosen;
  final ScrollController? scroll;

  @override
  State<PaintPage> createState() => _PaintPageState();
}

class _PaintPageState extends State<PaintPage> {
  late int chosen = widget.chosen;
  static final _four = [paperTorn, paperWindow, paperVines, paperRoom];

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: const GroupTop('Paint a cover'),
    (context, status) => ListView(
      controller: widget.scroll,
      clipBehavior: Clip.none,
      padding: EdgeInsets.fromLTRB(
        20,
        status + (widget.stage.pictures ? 4 : -24),
        20,
        PhoneChrome.clearanceOf(context) + 24,
      ),
      children: switch (widget.stage) {
        Painting.ready => _ready(),
        Painting.working => _working(),
        Painting.choosing => _choosing(),
        Painting.used => _used(),
        Painting.refused => _refused(),
      },
    ),
  );

  Widget _big(FrontBook book) => Center(child: SeatedCover(book, 264));

  Widget _title(String words) => text(
    words,
    28,
    weight: FontWeight.w700,
    tracking: -.8,
    height: 1.1,
    align: TextAlign.center,
  );

  Widget _note(String words, {double size = 17}) => text(
    words,
    size,
    color: quiet(context),
    tracking: -.3,
    align: TextAlign.center,
  );

  Widget _main(String label) => Center(
    child: SizedBox(width: 262, child: ResumeButton(label, icon: null)),
  );

  List<Widget> _ready() => [
    _big(wallpaper),
    gap(26),
    _title('A cover of its own'),
    gap(8),
    _note(
      'ChatGPT reads the book’s description and paints four pictures. '
      'WordPerch adds the title and the author.',
    ),
    gap(24),
    _main('Paint four covers'),
    gap(12),
    _note('Uses your ChatGPT plan', size: 15),
  ];

  List<Widget> _working() => [
    const _Pairs([_Unpainted(), _Unpainted(), _Unpainted(), _Unpainted()]),
    gap(22),
    _title('Painting'),
    gap(8),
    _note('You can leave. They’ll be waiting in the book’s details.'),
    gap(20),
    Center(child: Pill('Stop', () {})),
  ];

  List<Widget> _choosing() => [
    _Pairs([
      for (final (i, book) in _four.indexed)
        PickedCover(
          book,
          '',
          on: i == chosen,
          height: _high,
          take: () => setState(() => chosen = i),
        ),
    ]),
    gap(20),
    _main('Use this cover'),
    gap(14),
    Row(
      mainAxisAlignment: MainAxisAlignment.center,
      spacing: 8,
      children: [
        Pill('Keep the old one', () {}),
        Pill('Paint four more', () {}),
      ],
    ),
    gap(12),
    _note('Four more use your ChatGPT plan again.', size: 13),
  ];

  List<Widget> _used() => [
    _big(_four[chosen]),
    gap(14),
    _note('Painted by ChatGPT on 24 December', size: 13),
    gap(24),
    _title('The Yellow Wallpaper'),
    gap(4),
    _note('Charlotte Perkins Gilman'),
    gap(26),
    Center(
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 14,
        children: [
          const SeatedCover(wallpaper, 84),
          Pill('Go back to the original', () {}),
        ],
      ),
    ),
  ];

  List<Widget> _refused() => [
    _big(wallpaper),
    gap(26),
    _title('No more pictures for now'),
    gap(8),
    _note(
      'You’ve reached your ChatGPT plan’s limit for pictures. '
      'The book keeps the cover it has.',
    ),
    gap(24),
    Center(child: Pill('Choose a picture instead', () {})),
  ];
}

class _Pairs extends StatelessWidget {
  const _Pairs(this.four);
  final List<Widget> four;

  @override
  Widget build(BuildContext context) => Column(
    spacing: 18,
    children: [
      for (var i = 0; i < four.length; i += 2)
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 18,
          children: [four[i], four[i + 1]],
        ),
    ],
  );
}

class _Unpainted extends StatelessWidget {
  const _Unpainted();

  @override
  Widget build(BuildContext context) => Shimmer(
    Container(
      width: _high * 2 / 3,
      height: _high,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(6),
        color: Tones.of(context).ink.withValues(alpha: .13),
      ),
    ),
  );
}
