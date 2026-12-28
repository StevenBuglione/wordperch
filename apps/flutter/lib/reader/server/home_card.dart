import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/unbroken.dart';
import '../perch/look.dart';
import '../settings/pane.dart';
import '../settings/route.dart';
import '../wide/settings_pill.dart';
import 'balanced.dart';
import 'director.dart';
import 'ledge.dart';
import 'moment.dart';
import 'scene.dart';
import 'settings_list.dart';
import 'sky.dart';

class CardWords extends StatelessWidget {
  const CardWords(
    this.title, {
    this.note,
    this.since,
    this.share,
    this.action,
    this.act,
    this.later,
    this.putOff,
    super.key,
  });
  final String title;
  final String? note, since, action, later;
  final double? share;
  final VoidCallback? act, putOff;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final told = note?.split('\n\n') ?? const <String>[];
    if (SettingsPane.holds(context)) {
      return LayoutBuilder(
        builder: (context, box) =>
            _started(tones, told, abreast: PillsBeside.fit(context, box)),
      );
    }
    return _stacked(tones, told);
  }

  Widget _started(Tones tones, List<String> told, {required bool abreast}) =>
      Padding(
        padding: const EdgeInsets.fromLTRB(24, 0, 20, 20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            PillsBeside(
              abreast: abreast,
              pills: [
                if (later case final words?) PillButton(words, putOff),
                if (action case final words?)
                  PillButton(words, act, main: true),
              ],
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 4,
                children: [
                  Semantics(
                    header: true,
                    liveRegion: true,
                    child: Text(
                      title,
                      style: type(
                        22,
                        weight: FontWeight.w700,
                        tracking: -.5,
                        height: 1.2,
                        color: tones.ink,
                      ),
                    ),
                  ),
                  for (final line in [...told, ?since])
                    Semantics(
                      liveRegion: share != null,
                      child: Text(
                        line,
                        style: type(
                          15,
                          tracking: -.15,
                          height: 1.34,
                          color: tones.secondary,
                        ),
                      ),
                    ),
                ],
              ),
            ),
            if (share case final done?) CardProgress(title, done),
          ],
        ),
      );

  Widget _stacked(Tones tones, List<String> told) {
    return Padding(
      padding: EdgeInsets.fromLTRB(20, 0, 20, later == null ? 20 : 6),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Semantics(
            header: true,
            liveRegion: true,
            child: Balanced(
              title,
              type(
                22,
                weight: FontWeight.w700,
                tracking: -.5,
                height: 1.2,
                color: tones.ink,
              ),
            ),
          ),
          for (final (i, line) in [...told, ?since].indexed)
            Padding(
              padding: EdgeInsets.only(top: i > 0 && told.length > 1 ? 9 : 4),
              child: Semantics(
                liveRegion: share != null,
                child: Balanced(
                  line,
                  type(
                    15,
                    tracking: -.15,
                    height: 1.34,
                    color: tones.secondary,
                  ),
                ),
              ),
            ),
          if (share case final done?) CardProgress(title, done),
          if (action case final words?) ...[
            const SizedBox(height: 14),
            CardButton(words, act),
          ],
          if (later case final words?) Center(child: CardLater(words, putOff)),
        ],
      ),
    );
  }
}

class CardProgress extends StatelessWidget {
  const CardProgress(this.title, this.share, {super.key});
  final String title;
  final double share;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 18, 16, 6),
    child: ClipRRect(
      borderRadius: BorderRadius.circular(3),
      child: LinearProgressIndicator(
        value: share,
        semanticsLabel: title,
        minHeight: 6,
        color: Tones.of(context).accent,
        backgroundColor: Tones.of(context).ink.withValues(alpha: .14),
      ),
    ),
  );
}

class CardPress extends StatelessWidget {
  const CardPress(this.words, this.run, this.child, {super.key});
  final String words;
  final VoidCallback? run;
  final Widget child;

  @override
  Widget build(BuildContext context) => switch (run) {
    final act? => Press(words, act, child, radius: 25),
    null => Semantics(
      button: true,
      enabled: false,
      label: words,
      excludeSemantics: true,
      child: Opacity(opacity: .45, child: child),
    ),
  };
}

class CardLater extends StatelessWidget {
  const CardLater(
    this.words,
    this.run, {
    this.align = TextAlign.center,
    super.key,
  });
  final String words;
  final VoidCallback? run;
  final TextAlign align;

  @override
  Widget build(BuildContext context) => CardPress(
    words,
    run,
    Container(
      constraints: const BoxConstraints(minHeight: 44),
      padding: const EdgeInsets.symmetric(horizontal: 16),
      child: Center(
        widthFactor: 1,
        heightFactor: 1,
        child: Unbroken.of(
          context,
          Text(
            words,
            textAlign: align,
            style: type(17, tracking: -.3, color: Tones.of(context).accent),
          ),
        ),
      ),
    ),
  );
}

class CardButton extends StatelessWidget {
  const CardButton(this.words, this.run, {super.key});
  final String words;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return CardPress(
      words,
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 50),
        alignment: Alignment.center,
        padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 8),
        decoration: BoxDecoration(
          color: tones.accent,
          borderRadius: BorderRadius.circular(25),
        ),
        child: Unbroken.of(
          context,
          Text(
            words,
            textAlign: TextAlign.center,
            style: type(
              17,
              weight: FontWeight.w600,
              tracking: -.3,
              color: tones.accent.computeLuminance() > .3
                  ? const Color(0xff051320)
                  : Colors.white,
            ),
          ),
        ),
      ),
    );
  }
}

class SceneCard extends StatelessWidget {
  const SceneCard(
    this.director,
    this.moment, {
    required this.picture,
    required this.words,
    this.tapBird,
    super.key,
  });
  final HomeDirector director;
  final HomeMoment moment;
  final String picture;
  final Widget words;
  final VoidCallback? tapBird;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(bottom: ListMeasure.after(context)),
    child: SettingsCard(
      child: LayoutBuilder(
        builder: (context, room) => Stack(
          children: [
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              height: SceneMeasure.tall,
              child: Semantics(
                image: true,
                label: picture,
                child: HomeScene(
                  director,
                  moment,
                  palette: perchPalette(context),
                  ground: preferenceSurface(context),
                  framed: displayOf(context).roomy,
                ),
              ),
            ),
            if (tapBird case final tap?)
              Positioned.fromRect(
                rect: SceneMeasure.birdAt(
                  room.maxWidth,
                  framed: displayOf(context).roomy,
                ),
                child: ExcludeSemantics(
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: tap,
                  ),
                ),
              ),
            Padding(
              padding: const EdgeInsets.only(top: SceneMeasure.book + 22),
              child: words,
            ),
          ],
        ),
      ),
    ),
  );
}

class LedgeCard extends StatelessWidget {
  const LedgeCard(
    this.now, {
    required this.art,
    required this.picture,
    required this.words,
    this.under = const [],
    this.scale = 1.7,
    super.key,
  });
  final DateTime now;
  final LedgeArt art;
  final String picture;
  final Widget words;
  final List<String> under;
  final double scale;

  static const tall = 112.0;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(bottom: ListMeasure.after(context)),
    child: SettingsCard(
      child: LayoutBuilder(
        builder: (context, room) => _card(
          context,
          math.min(scale, (room.maxWidth - 40) / math.max(art.width, 1)),
        ),
      ),
    ),
  );

  Widget _card(BuildContext context, double scale) {
    final palette = perchPalette(context);
    final tones = Tones.of(context);
    return Stack(
      children: [
        Positioned(
          top: 0,
          left: 0,
          right: 0,
          height: tall + 62,
          child: Semantics(
            image: true,
            label: picture,
            child: CustomPaint(
              painter: _LedgeSky(
                HomeSky(now, dark: palette.dark),
                art,
                preferenceSurface(context),
                scale,
              ),
            ),
          ),
        ),
        if (under.isNotEmpty)
          Positioned(
            top: tall + 6,
            left: 0,
            right: 0,
            child: ExcludeSemantics(child: _days(tones, scale)),
          ),
        Padding(
          padding: EdgeInsets.only(top: tall + (under.isEmpty ? 20 : 34)),
          child: words,
        ),
      ],
    );
  }

  Widget _days(Tones tones, double scale) => MediaQuery.withNoTextScaling(
    child: Center(
      child: SizedBox(
        width: under.length * NightsKept.step * scale,
        child: Row(
          children: [
            for (final day in under)
              SizedBox(
                width: NightsKept.step * scale,
                child: Center(
                  widthFactor: 1,
                  child: Text(
                    day,
                    style: type(
                      13,
                      weight: FontWeight.w500,
                      color: tones.ink.withValues(alpha: .72),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    ),
  );
}

class _LedgeSky extends CustomPainter {
  const _LedgeSky(this.sky, this.art, this.ground, this.scale);
  final HomeSky sky;
  final LedgeArt art;
  final Color ground;
  final double scale;

  @override
  void paint(Canvas canvas, Size size) {
    sky.paintAir(canvas, Offset.zero & size, ground, 1);
    canvas
      ..drawRect(
        Rect.fromLTWH(20, LedgeCard.tall, size.width - 40, 1.2),
        Paint()..color = art.ink.withValues(alpha: .3),
      )
      ..save()
      ..translate((size.width - art.width * scale) / 2, LedgeCard.tall)
      ..scale(scale);
    art.paint(canvas, 60);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_LedgeSky old) =>
      old.sky != sky ||
      old.ground != ground ||
      old.scale != scale ||
      old.art.dark != art.dark;
}

class NewsChange extends StatelessWidget {
  const NewsChange({required this.child, super.key});
  final Widget child;
  static const _takes = Duration(milliseconds: 420);

  @override
  Widget build(BuildContext context) => MediaQuery.disableAnimationsOf(context)
      ? child
      : AnimatedSize(
          duration: _takes,
          curve: Curves.easeOutCubic,
          alignment: Alignment.topCenter,
          child: AnimatedSwitcher(
            duration: _takes,
            switchInCurve: const Interval(.35, 1, curve: Curves.easeOut),
            switchOutCurve: const Interval(.65, 1, curve: Curves.easeIn),
            layoutBuilder: (now, before) => Stack(
              alignment: Alignment.topCenter,
              children: [...before, ?now],
            ),
            child: child,
          ),
        );
}
