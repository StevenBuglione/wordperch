import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/perch/palette.dart';
import '../../reader/perch/pieces.dart';
import '../../ui/wp_glyph.dart';
import 'balanced.dart';
import 'director.dart';
import 'facts.dart';
import 'ledge.dart';
import 'place_line.dart';
import 'scene.dart';
import 'sky.dart';
import 'words.dart';

class ServerHomeA extends StatefulWidget {
  const ServerHomeA(
    this.facts, {
    this.arrives = false,
    this.openLetter,
    this.letterOpen = false,
    super.key,
  });
  final HomeFacts facts;
  final bool arrives;
  final ValueChanged<Rect>? openLetter;
  final bool letterOpen;

  @override
  State<ServerHomeA> createState() => _ServerHomeAState();
}

class _ServerHomeAState extends State<ServerHomeA>
    with SingleTickerProviderStateMixin {
  late final director = HomeDirector(clock: this, state: widget.facts.state);
  final _scene = GlobalKey();
  bool _opened = false;

  HomeFacts get facts => widget.facts;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final still = MediaQuery.disableAnimationsOf(context);
    if (_opened && director.still == still) return;
    _opened = true;
    director.open(still: still, arrives: widget.arrives);
  }

  @override
  void didUpdateWidget(ServerHomeA old) {
    super.didUpdateWidget(old);
    director
      ..become(facts.state)
      ..give(open: widget.letterOpen);
  }

  @override
  void dispose() {
    director.dispose();
    super.dispose();
  }

  void _act() {
    if (facts.state != HomeState.update || widget.openLetter == null) return;
    final box = _scene.currentContext!.findRenderObject()! as RenderBox;
    widget.openLetter?.call(
      HomeScene.letterAt(
        box.size.width,
      ).shift(box.localToGlobal(const Offset(0, HomeScene.above))),
    );
  }

  String get _picture => switch (facts.state) {
    HomeState.update => 'The bird holds a letter in its beak.',
    HomeState.trouble => 'The bird is looking at you.',
    _ when facts.late => 'The bird is asleep on its book. It’s night.',
    _ => 'The bird is sitting on its book.',
  };

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final sky = HomeSky(facts.now, dark: palette.dark);
    final width = MediaQuery.sizeOf(context).width;
    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: sky.paleInk
          ? SystemUiOverlayStyle.light
          : SystemUiOverlayStyle.dark,
      child: ColoredBox(
        color: palette.ground,
        child: Stack(
          children: [
            Positioned.fill(
              child: SingleChildScrollView(
                physics: const BouncingScrollPhysics(),
                child: Stack(
                  clipBehavior: Clip.none,
                  children: [
                    Positioned(
                      top: -HomeScene.above,
                      left: 0,
                      right: 0,
                      height: HomeScene.above + HomeScene.tall,
                      child: Semantics(
                        image: true,
                        label: _picture,
                        child: HomeScene(
                          director,
                          facts,
                          key: _scene,
                          palette: palette,
                          sky: sky,
                        ),
                      ),
                    ),
                    Positioned.fromRect(
                      rect: HomeScene.birdAt(width),
                      child: ExcludeSemantics(
                        child: GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: _act,
                        ),
                      ),
                    ),
                    _name(context, sky),
                    _below(context, palette),
                  ],
                ),
              ),
            ),
            _close(context),
          ],
        ),
      ),
    );
  }

  Widget _below(BuildContext context, PerchPalette palette) {
    final bottom = MediaQuery.paddingOf(context).bottom;
    return Padding(
      padding: EdgeInsets.fromLTRB(20, HomeScene.book + 30, 0, bottom + 24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.only(right: 20),
            child: HomeNews(facts, director: director, act: _act),
          ),
          const SizedBox(height: 18),
          for (final line in _lines(palette)) line,
        ],
      ),
    );
  }

  List<Widget> _lines(PerchPalette palette) {
    final dark = palette.dark;
    PlaceLine place(String title, String? fact, [LedgeArt? art]) => PlaceLine(
      title,
      fact,
      art: art,
      clock: director,
      open: () {},
      wrong: title == 'Backups' && facts.state == HomeState.trouble,
      strong: title == 'Updates' && facts.newer != null,
    );
    return [
      place(
        'People',
        peopleWords(facts),
        PeopleOnLine(
          dark,
          facts.people.length,
          facts.invited.length,
          asleep: facts.late,
        ),
      ),
      place(
        'Libraries',
        libraryWords(facts),
        BooksOnShelf(dark, facts.libraries),
      ),
      place('Backups', backupWords(facts), NightsKept(dark, facts.nights)),
      place('Plugins', pluginWords(facts), GiftsKept(dark, facts.gifts)),
      place(
        'Updates',
        updateWords(facts),
        facts.newer == null ? null : LetterWaiting(dark),
      ),
      if (facts.gifts.contains(Gift.music)) place('Music', '2 folders'),
      place('Problems', problemWords(facts)),
      place('Advanced', 'Tools and details'),
    ];
  }

  Widget _name(BuildContext context, HomeSky sky) {
    final ink = sky.paleInk ? const Color(0xffffffff) : const Color(0xff1c1c1e);
    return Positioned(
      top: MediaQuery.paddingOf(context).top,
      left: 68,
      right: 68,
      height: 44,
      child: Center(
        child: Press(
          '${facts.name}. Change the name',
          () {},
          SizedBox(
            height: 44,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Flexible(
                  child: MediaQuery.withClampedTextScaling(
                    maxScaleFactor: 1.35,
                    child: Text(
                      facts.name,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: type(
                        17,
                        weight: FontWeight.w600,
                        tracking: -.3,
                        color: ink,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 6),
                WpGlyph(
                  Icons.edit_outlined,
                  size: 15,
                  color: ink.withValues(alpha: .7),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _close(BuildContext context) => Positioned(
    top: MediaQuery.paddingOf(context).top,
    right: 16,
    child: FloatingControls(
      child: GlassSurface(
        child: circle('Close', Icons.close_rounded, () {}, flat: true),
      ),
    ),
  );
}

class HomeNews extends StatefulWidget {
  const HomeNews(
    this.facts, {
    required this.director,
    required this.act,
    super.key,
  });
  final HomeFacts facts;
  final HomeDirector director;
  final VoidCallback act;

  @override
  State<HomeNews> createState() => _HomeNewsState();
}

class _HomeNewsState extends State<HomeNews> {
  static const _change = Duration(milliseconds: 420);

  Widget _news(BuildContext context) {
    final words = homeWords(widget.facts);
    final palette = perchPalette(context);
    return Column(
      key: ValueKey(words.title),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          liveRegion: true,
          child: Balanced(
            words.title,
            type(
              28,
              weight: FontWeight.w700,
              tracking: -.8,
              height: 1.16,
              color: palette.ink,
            ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(10, 6, 10, 0),
          child: Balanced(
            words.note,
            type(17, tracking: -.25, height: 1.36, color: perchQuiet(context)),
          ),
        ),
        if (words.action case final action?) ...[
          const SizedBox(height: 18),
          PerchButton(action, widget.act),
        ],
        if (words.later case final later?)
          Padding(
            padding: const EdgeInsets.only(top: 2),
            child: Center(child: PerchLink(later, () {})),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    if (MediaQuery.disableAnimationsOf(context)) return _news(context);
    return AnimatedSize(
      duration: _change,
      curve: Curves.easeOutCubic,
      alignment: Alignment.topCenter,
      child: AnimatedSwitcher(
        duration: _change,
        switchInCurve: const Interval(.35, 1, curve: Curves.easeOut),
        switchOutCurve: const Interval(.65, 1, curve: Curves.easeIn),
        layoutBuilder: (now, before) =>
            Stack(alignment: Alignment.topCenter, children: [...before, ?now]),
        child: _news(context),
      ),
    );
  }
}
