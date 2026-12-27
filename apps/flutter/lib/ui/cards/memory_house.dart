import 'package:material_ui/material_ui.dart';

import '../hand_speed.dart';
import '../haptics.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../scene/spec.dart';
import '../typography.dart';
import 'house_frame.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class MemoryHouse extends StatefulWidget {
  const MemoryHouse({
    required this.rooms,
    required this.at,
    required this.hidden,
    required this.move,
    super.key,
  });
  final List<Fields> rooms;
  final int at;
  final bool hidden;
  final ValueChanged<int> move;
  @override
  State<MemoryHouse> createState() => _MemoryHouseState();
}

class _MemoryHouseState extends State<MemoryHouse> {
  final recalled = <int>{};
  late int last = widget.at;
  int came = 1;

  int get count => widget.rooms.length.clamp(0, 6);

  @override
  void didUpdateWidget(MemoryHouse old) {
    super.didUpdateWidget(old);
    if (old.hidden != widget.hidden) recalled.clear();
    if (widget.at < 0 || widget.at == last) return;
    came = widget.at > last ? 1 : -1;
    last = widget.at;
  }

  bool covered(int i) => widget.hidden && !recalled.contains(i);

  void lift(int i) {
    if (!covered(i)) return;
    Haptics.open();
    setState(() => recalled.add(i));
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      if (count == 0) return const SizedBox.shrink();
      final at = widget.at.clamp(-1, count - 1);
      final art = Size(box.maxWidth, box.maxHeight - 168);
      final plan = HousePlan(art, count);
      final f = at < 0 ? null : widget.rooms[at];
      return Column(
        children: [
          SizedBox(
            width: art.width,
            height: art.height,
            child: Follow(
              at < 0 ? 0 : 1,
              ms: 1000,
              ease: Curves.easeInOutCubic,
              (context, t) => _house(plan, art, t),
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 14, 24, 4),
              child: AnimatedSwitcher(
                duration: motion(context, 480),
                child: SizedBox(
                  key: ValueKey('$at${f != null && covered(at)}'),
                  width: double.infinity,
                  child: _said(f, f != null && covered(at)),
                ),
              ),
            ),
          ),
        ],
      );
    },
  );

  Widget _house(HousePlan plan, Size art, double t) {
    final room = last.clamp(0, count - 1);
    final from = plan.rooms[room];
    final full = Rect.fromLTWH(14, 12, art.width - 28, art.height - 18);
    final here = Rect.lerp(from, full, t)!;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        if (t < 1)
          Positioned.fill(
            child: Opacity(
              opacity: 1 - t,
              child: Transform.scale(
                scale: 1 + t * 1.1,
                alignment: Alignment(
                  from.center.dx / art.width * 2 - 1,
                  from.center.dy / art.height * 2 - 1,
                ),
                child: Stack(
                  children: [
                    Positioned.fill(
                      child: CustomPaint(
                        painter: HouseFrame(plan, BookTint.of(context)),
                      ),
                    ),
                    for (var i = 0; i < count; i++)
                      Positioned.fromRect(
                        rect: plan.rooms[i],
                        child: Semantics(
                          button: true,
                          label: widget.rooms[i].text('room'),
                          child: GestureDetector(
                            onTap: () {
                              Haptics.selection();
                              widget.move(i);
                            },
                            child: _room(i, 6, small: true),
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
        if (t > 0)
          Positioned.fromRect(
            rect: here,
            child: IgnorePointer(
              ignoring: t < .9,
              child: Opacity(
                opacity: (t * 4).clamp(0, 1),
                child: HandDetector(
                  onTap: () => lift(room),
                  onHorizontalDragEnd: (d) {
                    final v = d.velocity.pixelsPerSecond.dx;
                    if (v.abs() < 120) return;
                    Haptics.selection();
                    widget.move((room + (v < 0 ? 1 : -1)) % count);
                  },
                  child: AnimatedSwitcher(
                    duration: motion(context, 620),
                    switchInCurve: Curves.easeOutCubic,
                    switchOutCurve: Curves.easeInCubic,
                    transitionBuilder: (child, a) => FadeTransition(
                      opacity: a,
                      child: SlideTransition(
                        position: Tween(
                          begin: Offset(
                            child.key == ValueKey(room)
                                ? .3 * came
                                : -.3 * came,
                            0,
                          ),
                          end: Offset.zero,
                        ).animate(a),
                        child: child,
                      ),
                    ),
                    layoutBuilder: (now, before) => Stack(
                      fit: StackFit.expand,
                      children: [...before, ?now],
                    ),
                    child: KeyedSubtree(
                      key: ValueKey(room),
                      child: _room(room, 6 + 20 * t),
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }

  Widget _room(int i, double radius, {bool small = false}) {
    final f = widget.rooms[i];
    final tint = colorNamed(f.text('tint')) ?? const Color(0xff7a5238);
    return ClipRRect(
      borderRadius: BorderRadius.circular(radius),
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (f['scene'] != null)
            SceneView(f['scene'])
          else
            _Plinth(f.text('thing', 'book'), tint),
          DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  tint.withValues(alpha: .26),
                  tint.withValues(alpha: 0),
                  Colors.black.withValues(alpha: small ? .72 : .2),
                ],
                stops: const [0, .5, 1],
              ),
            ),
          ),
          AnimatedSlide(
            offset: Offset(0, covered(i) ? 0 : -1.2),
            duration: motion(context, 760),
            curve: Curves.easeInCubic,
            child: CustomPaint(painter: DustSheet()),
          ),
          if (small)
            Positioned(
              left: 0,
              right: 0,
              bottom: 0,
              child: Container(
                padding: const EdgeInsets.fromLTRB(8, 18, 8, 6),
                decoration: const BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [Color(0x00000000), Color(0xc0000000)],
                  ),
                ),
                child: Text(
                  f.text('room'),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: type(
                    13,
                    weight: FontWeight.w600,
                  ).copyWith(shadows: const [Shadow(blurRadius: 6)]),
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _said(Fields? f, bool covered) {
    if (f == null) {
      return Text(
        widget.hidden
            ? 'The ideas are under dust sheets. Walk in and say each one before you lift it.'
            : 'Tap a room to walk in. Each one holds an idea from the book.',
        style: type(17, color: cardQuiet, height: 1.4),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        Row(
          children: [
            Expanded(
              child: Text(
                f.text('room'),
                style: type(15, weight: FontWeight.w600, color: cardQuiet),
              ),
            ),
            GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () => widget.move(-1),
              child: Padding(
                padding: const EdgeInsets.fromLTRB(16, 10, 0, 10),
                child: Text(
                  'Whole house',
                  style: type(
                    15,
                    weight: FontWeight.w600,
                    color: BookTint.of(context).accent,
                  ),
                ),
              ),
            ),
          ],
        ),
        if (covered)
          Text(
            'What did you leave here? Tap the sheet to check.',
            style: type(17, color: cardQuiet, height: 1.36),
          )
        else
          Reveal(
            f.text('idea'),
            key: ValueKey(f.text('idea')),
            style: type(20, book: true, weight: FontWeight.w500, height: 1.28),
          ),
      ],
    );
  }
}

class _Plinth extends StatelessWidget {
  const _Plinth(this.kind, this.tint);
  final String kind;
  final Color tint;
  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      gradient: RadialGradient(
        center: const Alignment(0, -.1),
        radius: .95,
        colors: [
          Color.lerp(tint, const Color(0xffffe3b0), .5)!,
          Color.lerp(tint, Colors.black, .1)!,
          Color.lerp(tint, Colors.black, .6)!,
        ],
        stops: const [0, .5, 1],
      ),
    ),
    child: Stack(
      children: [
        Align(
          alignment: Alignment.bottomCenter,
          child: FractionallySizedBox(
            heightFactor: .2,
            widthFactor: 1,
            child: ColoredBox(color: Color.lerp(tint, Colors.black, .72)!),
          ),
        ),
        Align(
          alignment: const Alignment(0, .58),
          child: FractionallySizedBox(
            widthFactor: .78,
            heightFactor: .78,
            child: ThingIcon(kind),
          ),
        ),
      ],
    ),
  );
}
