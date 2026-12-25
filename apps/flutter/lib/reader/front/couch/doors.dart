import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/reading_settings.dart';
import '../../../domain/focus_line.dart';
import '../../../kit.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/glass.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/glass_menu.dart';
import '../../desk/open.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../reading_button.dart';
import 'lit.dart';
import 'opening.dart';
import 'said.dart';

class CouchDoors extends StatefulWidget {
  const CouchDoors(
    this.session,
    this.book,
    this.read,
    this.listen, {
    required this.chapter,
    this.height = 296,
    this.more,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction read, listen;
  final String chapter;
  final double height;
  final void Function(BuildContext button)? more;

  @override
  State<CouchDoors> createState() => _CouchDoorsState();
}

class _CouchDoorsState extends State<CouchDoors> {
  int _lit = 0;
  Said? _said;

  @override
  void initState() {
    super.initState();
    unawaited(_hear());
  }

  @override
  void didUpdateWidget(CouchDoors old) {
    super.didUpdateWidget(old);
    if (old.book.id != book.id ||
        old.book.percent != book.percent ||
        old.chapter != widget.chapter) {
      unawaited(_hear());
    }
  }

  Future<void> _hear() async {
    final asked = book;
    final said = await whereTheyStopped(widget.session, asked);
    if (mounted && asked.id == book.id) setState(() => _said = said);
  }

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
    final said = _said;
    return LayoutBuilder(
      builder: (context, box) {
        final rounds = [
          if (hasWhereStopped(widget.session, book))
            CouchButton(
              words.couchWhereStopped,
              Icons.history,
              () => unawaited(
                openWhereStopped(
                  context,
                  widget.session,
                  book,
                  read: widget.read,
                  listen: widget.listen,
                ),
              ),
              round: true,
              edge: widget.more == null,
            ),
          if (widget.more case final more?)
            Builder(
              builder: (button) => CouchButton(
                words.libraryMore,
                Icons.more_horiz,
                () => more(button),
                round: true,
              ),
            ),
        ];
        final room =
            box.maxWidth -
            _space -
            rounds.length * (CouchButton.heightIn(context) + _space);
        double wide(int i) => room * (i == _lit ? .61 : .39);
        return Row(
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
              _OneWord(said?.line ?? book.title),
            ),
            ...rounds,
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
        if (on) BookGlow.show(context, widget.session, CoverRef.of(book));
        if (on && _lit != index) setState(() => _lit = index);
      },
    ),
  );
}

class _Said extends StatelessWidget {
  const _Said(this.said, this.chapter, {required this.broad});
  final Said? said;
  final String chapter;
  final bool broad;

  @override
  Widget build(BuildContext context) {
    final line = said?.line ?? chapter;
    final before = said?.before;
    final size = switch (line.length) {
      < 28 => 58.0,
      < 60 => 46.0,
      < 110 => 38.0,
      _ => 33.0,
    };
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 42, vertical: 22),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (broad && before != null && line.length < 75) ...[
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
            lines: line.length < 110 ? 3 : 4,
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
