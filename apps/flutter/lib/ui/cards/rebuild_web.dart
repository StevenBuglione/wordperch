import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class RebuildWeb extends StatefulWidget {
  const RebuildWeb({
    required this.people,
    required this.bonds,
    required this.shown,
    required this.reveal,
    super.key,
  });
  final List<Person> people;
  final List<Bond> bonds;
  final bool shown;
  final ValueChanged<bool> reveal;
  @override
  State<RebuildWeb> createState() => _RebuildWebState();
}

class _RebuildWebState extends State<RebuildWeb> {
  final placed = <String, Offset>{};
  final links = <(String, String)>{};
  String? held, first;
  Size size = Size.zero;
  static const face = 54.0;

  Offset tray(int i) {
    final waiting = [
      for (final p in widget.people)
        if (!placed.containsKey(p.id)) p.id,
    ];
    final n = waiting.indexOf(widget.people[i].id);
    return Offset(
      size.width * (n + .5) / math.max(waiting.length, 1),
      size.height - 132,
    );
  }

  Offset spot(int i) => placed[widget.people[i].id] ?? tray(i);

  bool known(String a, String b) =>
      widget.bonds.any((k) => k.touches(a) && k.touches(b));

  bool drew(Bond b) =>
      links.contains((b.from, b.to)) || links.contains((b.to, b.from));

  void join(String a, String b) {
    if (a == b) return;
    Haptics.commit();
    if (!links.remove((a, b)) && !links.remove((b, a))) links.add((a, b));
  }

  void tap(String id) {
    if (!placed.containsKey(id) || widget.shown) return;
    setState(() {
      final from = first;
      if (from == null) {
        first = id;
        Haptics.select();
      } else {
        join(from, id);
        first = null;
      }
    });
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      size = box.biggest;
      final right = widget.bonds.where(drew).length;
      final wrong = links.where((l) => !known(l.$1, l.$2)).length;
      final ready = placed.length == widget.people.length;
      return Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned.fill(
            child: Follow(
              widget.shown ? 1 : 0,
              ms: 2200,
              ease: Curves.easeInOutCubic,
              (context, light) => Ambient(
                seconds: 6,
                builder: (context, turn, _) => CustomPaint(
                  painter: _WebPainter(
                    {
                      for (var i = 0; i < widget.people.length; i++)
                        widget.people[i].id: spot(i),
                    },
                    links,
                    widget.bonds,
                    drew,
                    known,
                    light,
                    turn,
                    first == null ? null : placed[first],
                    placed.isEmpty,
                  ),
                ),
              ),
            ),
          ),
          for (final (i, p) in widget.people.indexed) _face(i, p),
          Positioned(
            left: 24,
            right: 24,
            bottom: 10,
            child: widget.shown
                ? Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    spacing: 12,
                    children: [
                      Text(
                        'You remembered $right of ${widget.bonds.length}.${wrong == 0 ? '' : ' $wrong of yours isn’t in the book.'}',
                        textAlign: TextAlign.center,
                        style: type(18, weight: FontWeight.w600, tracking: -.2),
                      ),
                      BigButton('Try again', () {
                        setState(links.clear);
                        widget.reveal(false);
                      }, quiet: true),
                    ],
                  )
                : AnimatedOpacity(
                    opacity: ready ? 1 : .35,
                    duration: motion(context, 300),
                    child: BigButton('Show the book’s version', () {
                      if (!ready) return;
                      Haptics.commit();
                      setState(() => first = null);
                      widget.reveal(true);
                    }),
                  ),
          ),
        ],
      );
    },
  );

  Widget _face(int i, Person p) {
    final at = spot(i);
    final up = held == p.id, on = first == p.id;
    return AnimatedPositioned(
      key: ValueKey(p.id),
      duration: up ? Duration.zero : motion(context, 460),
      curve: const Cubic(.2, 1.1, .3, 1),
      left: at.dx - 45,
      top: at.dy - face / 2,
      width: 90,
      child: Semantics(
        button: true,
        label: p.name,
        child: GestureDetector(
          onTap: () => tap(p.id),
          onPanStart: widget.shown
              ? null
              : (_) => setState(() {
                  held = p.id;
                  placed[p.id] ??= at;
                  Haptics.press();
                }),
          onPanUpdate: widget.shown
              ? null
              : (d) => setState(() {
                  final next = placed[p.id]! + d.delta;
                  placed[p.id] = Offset(
                    next.dx.clamp(38, size.width - 38),
                    next.dy.clamp(38, size.height - 212),
                  );
                }),
          onPanEnd: (_) => setState(() => held = null),
          child: Column(
            children: [
              AnimatedScale(
                scale: up || on ? 1.16 : 1,
                duration: motion(context, 200),
                child: Medallion(
                  letter: p.short.replaceAll('The ', '')[0],
                  color: hueFor(p.id),
                  size: face,
                  dark: p.dark,
                  ring: on,
                ),
              ),
              const SizedBox(height: 5),
              Text(
                p.short,
                maxLines: 1,
                style: type(
                  13.5,
                  weight: FontWeight.w600,
                  height: 1.15,
                ).copyWith(shadows: const [Shadow(blurRadius: 6)]),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _WebPainter extends CustomPainter {
  _WebPainter(
    this.spots,
    this.links,
    this.bonds,
    this.drew,
    this.known,
    this.light,
    this.turn,
    this.from,
    this.empty,
  );
  final Map<String, Offset> spots;
  final Set<(String, String)> links;
  final List<Bond> bonds;
  final bool Function(Bond) drew;
  final bool Function(String, String) known;
  final double light, turn;
  final Offset? from;
  final bool empty;

  @override
  void paint(Canvas canvas, Size size) {
    if (empty) {
      final c = Offset(size.width / 2, size.height * .38);
      canvas.drawCircle(
        c,
        104 + 4 * wave(turn),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.4
          ..color = const Color(0x40ffffff),
      );
      drawWords(
        canvas,
        'Drag everyone up here,\nthen tap two people to connect them.',
        c,
        type(17, color: const Color(0xffc9c4c8), height: 1.4),
        width: 190,
      );
    }
    for (final (a, b) in links) {
      final p = spots[a]!, q = spots[b]!;
      final real = known(a, b);
      canvas.drawLine(
        p,
        q,
        Paint()
          ..strokeCap = StrokeCap.round
          ..strokeWidth = 3
          ..color = Color.lerp(
            const Color(0xffe8e2da),
            real ? const Color(0xffffd98a) : const Color(0x33ff6a55),
            light,
          )!,
      );
      if (!real && light > .6) {
        drawWords(
          canvas,
          'Not in the book',
          Offset.lerp(p, q, .5)!,
          type(13, color: Color.fromRGBO(255, 160, 140, (light - .6) * 2.4)),
        );
      }
    }
    if (light <= 0) return;
    for (final (i, b) in bonds.indexed) {
      final p = spots[b.from], q = spots[b.to];
      if (p == null || q == null) continue;
      final local = ((light - i / bonds.length * .5) / .5).clamp(0.0, 1.0);
      if (local == 0) continue;
      final hit = drew(b);
      final color = hit ? const Color(0xffffd98a) : const Color(0xff8fd6ff);
      final end = Offset.lerp(p, q, local)!;
      canvas.drawLine(
        p,
        end,
        glowPaint(
          color,
          hit ? 6 : 11,
          (hit ? .6 : .75 + .25 * wave(turn, i * .2)) * local,
        )..strokeWidth = hit ? 7 : 9,
      );
      if (!hit) {
        canvas.drawLine(
          p,
          end,
          Paint()
            ..strokeWidth = 2
            ..color = Colors.white,
        );
      }
      if (local > .8) {
        final span = q - p;
        final along = span.dx.abs() < 60
            ? (span.dy > 0 ? .6 : .4)
            : span.dy.abs() > 60
            ? .36
            : .5;
        final mid = Offset.lerp(p, q, along)!;
        drawWords(
          canvas,
          b.label,
          mid - const Offset(0, 10),
          type(
            13.5,
            weight: FontWeight.w600,
            color: Color.lerp(color, Colors.white, .45)!,
          ).copyWith(
            shadows: const [Shadow(blurRadius: 5), Shadow(blurRadius: 9)],
          ),
          within: Offset.zero & size,
        );
      }
    }
  }

  @override
  bool shouldRepaint(_WebPainter old) => true;
}
