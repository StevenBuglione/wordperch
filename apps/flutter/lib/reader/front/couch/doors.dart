import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/reading_settings.dart';
import '../../../domain/focus_line.dart';
import '../../../domain/sentences.dart';
import '../../../kit.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/glass.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/glass_menu.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_spot.dart';
import '../../shelves.dart';
import '../reading_button.dart';
import 'opening.dart';

({String? before, String line})? sentenceAt(ReadingSpot? spot) {
  final ready = spot?.ready;
  if (ready == null) return null;
  final from = (ready.offset - 400).clamp(0, ready.source.length);
  final to = (ready.offset + 500).clamp(0, ready.source.length);
  final near = ready.source.substring(from, to);
  String? before;
  var end = 0;
  for (final sentence in sentencesOf(near)) {
    final start = near.indexOf(sentence, end);
    if (start < 0) return null;
    end = start + sentence.length;
    final said = sentence.replaceAll(RegExp(r'\s+'), ' ').trim();
    if (from + end > ready.offset && said.length >= 12) {
      return said.length > 130 ? null : (before: before, line: said);
    }
    if (start > 0) before = said;
  }
  return null;
}

class CouchDoors extends StatefulWidget {
  const CouchDoors(
    this.session,
    this.book,
    this.read,
    this.listen, {
    required this.chapter,
    this.spot,
    this.height = 296,
    this.more,
    this.stopped,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction read, listen;
  final String chapter;
  final ReadingSpot? spot;
  final double height;
  final void Function(BuildContext button)? more;
  final VoidCallback? stopped;

  @override
  State<CouchDoors> createState() => _CouchDoorsState();
}

class _CouchDoorsState extends State<CouchDoors> {
  int _lit = 0;

  static const _space = 26.0;

  CatalogBook get book => widget.book;

  void _go(ReadingWay way) =>
      unawaited(readIn(widget.session, book, way, () => widget.read(book)));

  Future<void> _choose(BuildContext context) async {
    final words = context.words;
    final names = {
      ReadingWay.listen: words.settingsListen,
      ReadingWay.focus: words.settingsFocus,
      ReadingWay.page: words.settingsPage,
    };
    final chosen = await showGlassMenu<ReadingWay>(
      context,
      dismiss: words.commonClose,
      origin: AlignmentDirectional.topStart,
      width: 360,
      items: [
        for (final MapEntry(:key, :value) in names.entries)
          GlassMenuItem(key, value, readingMarks[key]!, checked: false),
      ],
    );
    if (chosen == null) return;
    if (chosen == ReadingWay.listen) return widget.listen(book);
    _go(chosen);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final said = sentenceAt(widget.spot);
    return LayoutBuilder(
      builder: (context, box) {
        final more = widget.more, stopped = widget.stopped;
        final asides = [
          if (stopped != null)
            (words.couchWhereStopped, Icons.history, (_) => stopped()),
          if (more != null) (words.libraryMore, Icons.more_horiz, more),
        ];
        final room =
            box.maxWidth - _space - asides.length * (CouchButton.tall + _space);
        double wide(int i) => room * (i == _lit ? .61 : .39);
        return Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: _space,
          children: [
            _door(
              0,
              wide(0),
              words.settingsListen,
              words.libraryCouchListen,
              () => widget.listen(book),
              _Said(said, widget.chapter, broad: _lit == 0),
            ),
            _door(
              1,
              wide(1),
              words.settingsFocus,
              words.libraryCouchFocus,
              () => _go(ReadingWay.focus),
              _OneWord(said?.line ?? widget.chapter),
            ),
            for (final (name, mark, run) in asides)
              Padding(
                padding: EdgeInsets.only(
                  top: (widget.height - CouchButton.tall) / 2,
                ),
                child: Builder(
                  builder: (button) =>
                      CouchButton(name, mark, () => run(button), round: true),
                ),
              ),
          ],
        );
      },
    );
  }

  Widget _door(
    int index,
    double width,
    String name,
    String note,
    VoidCallback run,
    Widget face,
  ) => Builder(
    builder: (place) => Press(
      name,
      run,
      Builder(
        builder: (context) {
          final up = Standing.of(context);
          return AnimatedContainer(
            duration: motion(context, 260),
            curve: Curves.easeOutCubic,
            width: width,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Lifted(
                  radius: 30,
                  by: 1.035,
                  tilt: .5,
                  child: SizedBox(
                    height: widget.height,
                    width: double.infinity,
                    child: CouchGlass(
                      radius: 30,
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(30),
                        child: DecoratedBox(
                          decoration: BoxDecoration(
                            gradient: LinearGradient(
                              begin: Alignment.topLeft,
                              end: Alignment.bottomRight,
                              colors: index == 0
                                  ? const [Color(0x4d000000), Color(0x73000000)]
                                  : const [
                                      Color(0xe60d1011),
                                      Color(0xf2050707),
                                    ],
                            ),
                          ),
                          child: face,
                        ),
                      ),
                    ),
                  ),
                ),
                gap(20),
                Padding(
                  padding: const EdgeInsets.only(left: 6),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        name,
                        35,
                        weight: FontWeight.w600,
                        tracking: -.7,
                        lines: 1,
                        color: up ? Tones.of(context).ink : onLight(context),
                      ),
                      text(
                        note,
                        26,
                        tracking: -.2,
                        lines: 1,
                        color: onLight(context),
                      ),
                    ],
                  ),
                ),
              ],
            ),
          );
        },
      ),
      look: FocusLook.own,
      first: index == 0,
      onLongPress: () => unawaited(_choose(place)),
      focusChanged: (on) {
        if (on && _lit != index) setState(() => _lit = index);
      },
    ),
  );
}

class _Said extends StatelessWidget {
  const _Said(this.said, this.chapter, {required this.broad});
  final ({String? before, String line})? said;
  final String chapter;
  final bool broad;

  @override
  Widget build(BuildContext context) {
    final line = said?.line ?? chapter;
    final before = said?.before;
    final size = switch (line.length) {
      < 28 => 58.0,
      < 60 => 46.0,
      _ => 38.0,
    };
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 42, vertical: 22),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (broad && before != null && before.length < 50) ...[
            text(
              before,
              28,
              book: true,
              tracking: -.3,
              lines: 1,
              color: Tones.of(context).ink.withValues(alpha: .74),
            ),
            gap(10),
          ],
          text(
            line,
            broad ? size : size * .78,
            book: true,
            weight: FontWeight.w500,
            tracking: -size * .018,
            height: 1.16,
            lines: broad ? 3 : 4,
          ),
        ],
      ),
    );
  }
}

class _OneWord extends StatelessWidget {
  const _OneWord(this.line);
  final String line;

  @override
  Widget build(BuildContext context) {
    final word = RegExp(r"[\p{L}\p{M}’'-]+", unicode: true)
        .allMatches(line)
        .map((found) => found[0]!)
        .fold('', (best, next) => next.length > best.length ? next : best);
    final pivot = focusPivot(word);
    final ink = Tones.of(context).ink;
    return Center(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 40),
        child: FittedBox(
          fit: BoxFit.scaleDown,
          child: Text.rich(
            TextSpan(
              style: type(
                104,
                weight: FontWeight.w500,
                tracking: -3,
                color: ink,
              ),
              children: [
                TextSpan(text: word.substring(0, pivot.start)),
                TextSpan(
                  text: word.substring(pivot.start, pivot.end),
                  style: const TextStyle(color: gold),
                ),
                TextSpan(text: word.substring(pivot.end)),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
