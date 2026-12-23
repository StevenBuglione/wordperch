import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../scene/spec.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';

class PosterWall extends StatefulWidget {
  const PosterWall({
    required this.styles,
    required this.scene,
    required this.quote,
    required this.source,
    required this.save,
    super.key,
  });
  final List<Fields> styles;
  final Object? scene;
  final String quote, source;
  final VoidCallback save;
  @override
  State<PosterWall> createState() => _PosterWallState();
}

class _PosterWallState extends State<PosterWall> {
  final pages = PageController(viewportFraction: .8);
  int at = 0;
  bool saved = false;

  @override
  void dispose() {
    pages.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    children: [
      Expanded(
        child: PageView.builder(
          controller: pages,
          clipBehavior: Clip.none,
          itemCount: widget.styles.length,
          onPageChanged: (i) {
            Haptics.select();
            setState(() {
              at = i;
              saved = false;
            });
          },
          itemBuilder: (context, i) => AnimatedBuilder(
            animation: pages,
            builder: (context, child) {
              final page = pages.hasClients && pages.position.haveDimensions
                  ? pages.page!
                  : at.toDouble();
              final off = (i - page).clamp(-1.0, 1.0);
              return Transform(
                alignment: Alignment.center,
                transform: Matrix4.identity()
                  ..setEntry(3, 2, .0011)
                  ..rotateY(-off * .5)
                  ..scaleByDouble(
                    1 - off.abs() * .09,
                    1 - off.abs() * .09,
                    1,
                    1,
                  ),
                child: child,
              );
            },
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 18, horizontal: 7),
              child: Center(
                child: AspectRatio(
                  aspectRatio: .66,
                  child: DecoratedBox(
                    decoration: const BoxDecoration(
                      boxShadow: [
                        BoxShadow(
                          color: Color(0xaa000000),
                          blurRadius: 36,
                          offset: Offset(0, 18),
                        ),
                      ],
                    ),
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(16),
                      child: _Poster(
                        widget.styles[i].text('layout'),
                        widget.styles[i]['scene'] ?? widget.scene,
                        colorNamed(widget.styles[i].text('color')) ??
                            const Color(0xff2f3d63),
                        widget.quote,
                        widget.source,
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
      AnimatedSwitcher(
        duration: motion(context, 300),
        child: Text(
          widget.styles[at].text('name'),
          key: ValueKey(at),
          style: type(17, weight: FontWeight.w600),
        ),
      ),
      Padding(
        padding: const EdgeInsets.fromLTRB(24, 16, 24, 14),
        child: BigButton(saved ? 'Kept in your notebook' : 'Keep this one', () {
          if (saved) return;
          Haptics.commit();
          setState(() => saved = true);
          widget.save();
        }, quiet: saved),
      ),
    ],
  );
}

class _Poster extends StatelessWidget {
  const _Poster(this.layout, this.scene, this.color, this.quote, this.source);
  final String layout, quote, source;
  final Object? scene;
  final Color color;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => switch (layout) {
      'print' => _print(box.maxWidth),
      'arch' => _arch(box.maxWidth),
      _ => _full(box.maxWidth),
    },
  );

  Widget _full(double w) => ColoredBox(
    color: Color.lerp(color, Colors.black, .72)!,
    child: Stack(
      fit: StackFit.expand,
      children: [
        Align(
          alignment: Alignment.bottomCenter,
          child: FractionallySizedBox(
            widthFactor: 1,
            heightFactor: .74,
            child: SoftEdges(top: w * .34, bottom: 0, child: SceneView(scene)),
          ),
        ),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [Color(0x00000000), Color(0xa6000000)],
              stops: [.74, 1],
            ),
          ),
        ),
        Padding(
          padding: EdgeInsets.fromLTRB(w * .1, w * .11, w * .1, w * .08),
          child: Column(
            children: [
              Expanded(flex: 9, child: _words(w, Colors.white)),
              const Spacer(flex: 14),
              _credit(w, const Color(0xe6ffffff)),
            ],
          ),
        ),
      ],
    ),
  );

  Widget _print(double w) {
    final ink = Color.lerp(color, Colors.black, .62)!;
    return ColoredBox(
      color: const Color(0xfff4ead6),
      child: Padding(
        padding: EdgeInsets.all(w * .065),
        child: Column(
          children: [
            Expanded(
              flex: 11,
              child: DecoratedBox(
                position: DecorationPosition.foreground,
                decoration: BoxDecoration(
                  border: Border.all(color: ink, width: 1.4),
                ),
                child: SizedBox.expand(child: SceneView(scene)),
              ),
            ),
            SizedBox(height: w * .05),
            Expanded(flex: 8, child: _words(w, ink)),
            SizedBox(height: w * .03),
            _credit(w, ink.withValues(alpha: .78)),
          ],
        ),
      ),
    );
  }

  Widget _arch(double w) {
    final light = Color.lerp(color, const Color(0xfffff0cf), .82)!;
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color.lerp(color, Colors.black, .22)!,
            Color.lerp(color, Colors.black, .6)!,
          ],
        ),
      ),
      child: Padding(
        padding: EdgeInsets.all(w * .045),
        child: DecoratedBox(
          decoration: BoxDecoration(
            border: Border.all(color: light, width: 1.6),
            borderRadius: BorderRadius.circular(8),
          ),
          child: Padding(
            padding: EdgeInsets.fromLTRB(w * .07, w * .06, w * .07, 0),
            child: Column(
              children: [
                Expanded(flex: 8, child: _words(w, light)),
                SizedBox(height: w * .025),
                _credit(w, light.withValues(alpha: .86)),
                SizedBox(height: w * .05),
                Expanded(
                  flex: 11,
                  child: FractionallySizedBox(
                    widthFactor: .86,
                    child: DecoratedBox(
                      position: DecorationPosition.foreground,
                      decoration: BoxDecoration(
                        border: Border.all(color: light, width: 2.4),
                        borderRadius: BorderRadius.vertical(
                          top: Radius.circular(w * .36),
                        ),
                      ),
                      child: ClipRRect(
                        borderRadius: BorderRadius.vertical(
                          top: Radius.circular(w * .36),
                        ),
                        child: SizedBox.expand(child: SceneView(scene)),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _words(double w, Color color) => LayoutBuilder(
    builder: (context, box) => FittedBox(
      fit: BoxFit.scaleDown,
      child: SizedBox(
        width: box.maxWidth,
        child: Text(
          quote,
          textAlign: TextAlign.center,
          style: type(
            w * (quote.length > 60 ? .092 : .12),
            book: true,
            weight: FontWeight.w600,
            color: color,
            height: 1.2,
            optical: true,
          ),
        ),
      ),
    ),
  );

  Widget _credit(double w, Color color) => Text(
    source,
    maxLines: 1,
    overflow: TextOverflow.ellipsis,
    style: type((w * .05).clamp(12, 17), weight: FontWeight.w600, color: color),
  );
}
