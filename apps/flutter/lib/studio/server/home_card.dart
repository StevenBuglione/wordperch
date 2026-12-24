import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/perch/look.dart';
import '../../reader/settings/route.dart';
import 'balanced.dart';
import 'director.dart';
import 'facts.dart';
import 'ledge.dart';
import 'scene.dart';
import 'settings_list.dart';
import 'sky.dart';

class CardWords extends StatelessWidget {
  const CardWords(
    this.title,
    this.note, {
    this.action,
    this.act,
    this.later,
    this.putOff,
    super.key,
  });
  final String title, note;
  final String? action, later;
  final VoidCallback? act, putOff;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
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
          const SizedBox(height: 4),
          Balanced(
            note,
            type(15, tracking: -.15, height: 1.34, color: tones.secondary),
          ),
          if (action case final words?) ...[
            const SizedBox(height: 14),
            CardButton(words, act ?? () {}),
          ],
          if (later case final words?)
            Center(
              child: Press(
                words,
                putOff ?? () {},
                Container(
                  constraints: const BoxConstraints(minHeight: 44),
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  alignment: Alignment.center,
                  child: Text(
                    words,
                    style: type(17, tracking: -.3, color: tones.accent),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class CardButton extends StatelessWidget {
  const CardButton(this.words, this.run, {super.key});
  final String words;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Press(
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
        child: Text(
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
      radius: 25,
    );
  }
}

class SceneCard extends StatelessWidget {
  const SceneCard(
    this.director,
    this.facts, {
    required this.picture,
    required this.words,
    this.scene,
    this.tapBird,
    super.key,
  });
  final HomeDirector director;
  final HomeFacts facts;
  final String picture;
  final Widget words;
  final GlobalKey? scene;
  final VoidCallback? tapBird;

  static const fit = SceneFit.card;

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    return Padding(
      padding: const EdgeInsets.only(bottom: ListMeasure.between),
      child: SettingsCard(
        child: LayoutBuilder(
          builder: (context, room) => Stack(
            children: [
              Positioned(
                top: 0,
                left: 0,
                right: 0,
                height: fit.tall,
                child: Semantics(
                  image: true,
                  label: picture,
                  child: HomeScene(
                    director,
                    facts,
                    key: scene,
                    palette: palette,
                    sky: HomeSky(
                      facts.now,
                      dark: palette.dark,
                      peak: 40,
                      clear: 176,
                      horizon: 128,
                    ),
                    fit: fit,
                    ground: preferenceSurface(context),
                  ),
                ),
              ),
              if (tapBird case final tap?)
                Positioned.fromRect(
                  rect: fit.birdAt(room.maxWidth),
                  child: ExcludeSemantics(
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: tap,
                    ),
                  ),
                ),
              Padding(
                padding: EdgeInsets.only(top: fit.book + 22),
                child: words,
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class LedgeCard extends StatelessWidget {
  const LedgeCard(
    this.facts, {
    required this.art,
    required this.picture,
    required this.words,
    this.under = const [],
    this.scale = 1.7,
    super.key,
  });
  final HomeFacts facts;
  final LedgeArt art;
  final String picture;
  final Widget words;
  final List<String> under;
  final double scale;

  static const tall = 112.0;

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final tones = Tones.of(context);
    return Padding(
      padding: const EdgeInsets.only(bottom: ListMeasure.between),
      child: SettingsCard(
        child: Stack(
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
                    HomeSky(
                      facts.now,
                      dark: palette.dark,
                      peak: 40,
                      clear: 176,
                      horizon: 128,
                    ),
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
                child: ExcludeSemantics(child: _days(tones)),
              ),
            Padding(
              padding: EdgeInsets.only(top: tall + (under.isEmpty ? 20 : 34)),
              child: words,
            ),
          ],
        ),
      ),
    );
  }

  Widget _days(Tones tones) => MediaQuery.withNoTextScaling(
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
      old.sky.now != sky.now ||
      old.ground != ground ||
      old.scale != scale ||
      old.art.dark != art.dark;
}
