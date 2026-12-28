import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import '../hand_speed.dart';
import '../haptics.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';

class Deck extends StatefulWidget {
  const Deck({
    required this.cards,
    required this.index,
    required this.sort,
    super.key,
  });
  final List<Fields> cards;
  final int index;
  final ValueChanged<bool> sort;
  @override
  State<Deck> createState() => _DeckState();
}

class _DeckState extends State<Deck> with TickerProviderStateMixin {
  late final fly = AnimationController.unbounded(vsync: this, value: 0);
  late final flip = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 560),
  );
  double lift = 0;
  bool leaving = false;

  @override
  void didUpdateWidget(Deck old) {
    super.didUpdateWidget(old);
    if (old.index == widget.index) return;
    fly.value = 0;
    flip.value = 0;
    lift = 0;
    leaving = false;
  }

  @override
  void dispose() {
    fly.dispose();
    flip.dispose();
    super.dispose();
  }

  void turn() {
    if (leaving) return;
    Haptics.press();
    unawaited(flip.value > .5 ? flip.reverse() : flip.forward());
  }

  Future<void> away(bool knew, [double speed = 0]) async {
    if (leaving || widget.index >= widget.cards.length) return;
    leaving = true;
    Haptics.set();
    await fly.animateTo(
      knew ? 520 : -520,
      duration: Duration(milliseconds: speed.abs() > 900 ? 210 : 320),
      curve: Curves.easeIn,
    );
    if (mounted) widget.sort(knew);
  }

  void release(DragEndDetails d) {
    final speed = d.velocity.pixelsPerSecond.dx;
    final far = fly.value.abs() > 110;
    final flung = speed.abs() > 800 && speed * fly.value > 0;
    if (far || flung) {
      unawaited(away(fly.value > 0, speed));
      return;
    }
    fly.animateWith(
      SpringSimulation(
        const SpringDescription(mass: 1, stiffness: 320, damping: 21),
        fly.value,
        0,
        speed,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final left = widget.cards.length - widget.index;
    return Column(
      children: [
        SizedBox(
          height: 440,
          child: AnimatedBuilder(
            animation: Listenable.merge([fly, flip]),
            builder: (context, _) {
              final pull = (fly.value.abs() / 200).clamp(0.0, 1.0);
              return Stack(
                alignment: Alignment.topCenter,
                clipBehavior: Clip.none,
                children: [
                  if (left <= 0)
                    const SizedBox.shrink()
                  else
                    for (var depth = math.min(2, left - 1); depth >= 0; depth--)
                      _layer(depth, pull),
                ],
              );
            },
          ),
        ),
        const SizedBox(height: 14),
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 16,
          children: [
            _choice('Not yet', false),
            Text(
              left <= 0
                  ? 'Done'
                  : '${widget.index + 1} of ${widget.cards.length}',
              style: type(15, color: cardQuiet),
            ),
            _choice('Got it', true),
          ],
        ),
      ],
    );
  }

  Widget _choice(String label, bool knew) => AnimatedBuilder(
    animation: fly,
    builder: (context, _) {
      final heat = ((knew ? fly.value : -fly.value) / 140).clamp(0.0, 1.0);
      final color = knew ? const Color(0xff5fd694) : const Color(0xffff9f6b);
      return Semantics(
        button: true,
        child: GestureDetector(
          onTap: () => away(knew),
          child: Transform.scale(
            scale: 1 + heat * .12,
            child: Container(
              width: 116,
              height: 50,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(30),
                color: Color.lerp(const Color(0x1fffffff), color, heat),
              ),
              child: Text(
                label,
                style: type(
                  16.5,
                  weight: FontWeight.w600,
                  color: Color.lerp(
                    Color.lerp(color, Colors.white, .3),
                    Colors.black,
                    heat,
                  )!,
                ),
              ),
            ),
          ),
        ),
      );
    },
  );

  Widget _layer(int depth, double pull) {
    final card = widget.cards[widget.index + depth];
    final back = math.max(0, depth - pull).toDouble();
    final top = depth == 0;
    final angle = top ? flip.value * math.pi : 0.0;
    final behind = angle > math.pi / 2;
    final face = _Face(card, back: behind, tone: (widget.index + depth) % 4);
    Widget body = Transform(
      alignment: Alignment.center,
      transform: Matrix4.identity()
        ..setEntry(3, 2, .0011)
        ..rotateY(angle),
      child: behind
          ? Transform(
              alignment: Alignment.center,
              transform: Matrix4.identity()..rotateY(math.pi),
              child: face,
            )
          : face,
    );
    if (top) {
      body = HandDetector(
        onTap: turn,
        dragStartBehavior: DragStartBehavior.down,
        onHorizontalDragUpdate: (d) => fly.value += d.delta.dx,
        onHorizontalDragEnd: release,
        child: Transform.translate(
          offset: Offset(fly.value, fly.value.abs() * .07),
          child: Transform.rotate(angle: fly.value / 1100, child: body),
        ),
      );
    }
    return Positioned(
      top: 8 + back * 15,
      left: 0,
      right: 0,
      height: 404,
      child: Transform.scale(
        scale: 1 - back * .055,
        alignment: Alignment.bottomCenter,
        child: Opacity(opacity: (1 - back * .3).clamp(0, 1), child: body),
      ),
    );
  }
}

class _Face extends StatelessWidget {
  const _Face(this.card, {required this.back, required this.tone});
  final Fields card;
  final bool back;
  final int tone;

  static const tones = [
    [Color(0xff8f2230), Color(0xff2e0b14)],
    [Color(0xff2f4c86), Color(0xff0e1730)],
    [Color(0xff7a5a24), Color(0xff271a08)],
    [Color(0xff2a6a5c), Color(0xff0a211d)],
  ];

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.all(26),
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(32),
      gradient: back
          ? const LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [Color(0xfff8efe2), Color(0xffe6d8c4)],
            )
          : LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: tones[tone],
            ),
      border: Border.all(color: const Color(0x2effffff), width: .8),
      boxShadow: const [
        BoxShadow(
          color: Color(0x80000000),
          blurRadius: 30,
          offset: Offset(0, 16),
        ),
      ],
    ),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          back ? card.text('source') : card.text('kind'),
          style: type(
            14.5,
            weight: FontWeight.w600,
            color: back ? const Color(0xff8b5d43) : const Color(0xccffffff),
          ),
        ),
        const Spacer(),
        Text(
          back ? card.text('back') : card.text('front'),
          style: type(
            back ? 23 : 33,
            book: true,
            weight: FontWeight.w500,
            color: back ? const Color(0xff271b14) : Colors.white,
            height: back ? 1.32 : 1.1,
            tracking: back ? -.1 : -.6,
            optical: true,
          ),
        ),
        const Spacer(),
        Text(
          back ? 'Swipe right if you knew it' : 'Tap to turn it over',
          style: type(
            14.5,
            color: back ? const Color(0xff7a6656) : const Color(0xb3ffffff),
          ),
        ),
      ],
    ),
  );
}
