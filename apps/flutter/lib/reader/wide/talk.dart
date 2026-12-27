import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/foot_room.dart';
import '../chat/phone_passage.dart';
import '../composer/hub.dart';
import '../composer/open_book.dart' show PagePassage;
import '../device_style.dart';
import '../display_options.dart';
import '../page_tone.dart';
import '../reading_session.dart';
import 'leave.dart';
import 'room.dart';

class PageSpread extends InheritedWidget {
  const PageSpread({required this.two, required super.child, super.key});
  final bool two;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PageSpread>()?.two ??
      WideRoom(MediaQuery.sizeOf(context).width).besides;

  @override
  bool updateShouldNotify(PageSpread old) => old.two != two;
}

class BesideLook {
  const BesideLook._(this.paper, this.tone);

  factory BesideLook.of(BuildContext context, ReadingSession? reader) {
    final paper = switch (reader) {
      final r? when !r.focus && !r.playing => PageTone.of(
        context,
        r,
      ).palette(context).background,
      _ => Colors.black,
    };
    return BesideLook._(paper, pageControlsTone(context, paper));
  }

  final Color paper;
  final Tones tone;
}

class BesideTalk extends StatefulWidget {
  const BesideTalk({
    required this.hub,
    required this.passage,
    required this.leave,
    required this.turned,
    required this.look,
    required this.child,
    this.find,
    super.key,
  });
  final VoidCallback? find;
  final ChatHub? hub;
  final BesideLook look;
  final PagePassage? passage;
  final VoidCallback leave, turned;
  final Widget child;

  @override
  State<BesideTalk> createState() => _BesideTalk();
}

class _BesideTalk extends State<BesideTalk> {
  bool _moving = false;

  @override
  void didUpdateWidget(BesideTalk old) {
    super.didUpdateWidget(old);
    if ((old.hub == null) != (widget.hub == null)) _moving = true;
  }

  void _turnToPage(ChatHub hub) {
    if (hub.desk.focus.hasFocus) widget.turned();
  }

  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).roomy) return widget.child;
    final BesideTalk(:hub, :passage, :leave, :look, :child) = widget;
    final around = MediaQuery.of(context);
    final room = WideRoom(around.size.width);
    final open = hub != null;
    final beside = room.besides;
    const inset = WideRoom.inset;
    final foot = FootRoom.over(around.padding.bottom, otherwise: inset);
    final low = WideRoom.below(around.size.height);
    final taken = !open
        ? Size.zero
        : beside
        ? const Size(WideRoom.talk + inset, 0)
        : Size(0, low);
    final page = Size(
      around.size.width - taken.width,
      around.size.height - taken.height,
    );
    final panel = beside
        ? Size(WideRoom.talk, around.size.height - _top(around) - foot)
        : Size(around.size.width - 2 * inset, low - foot);
    final time = _moving ? motion(context, 320) : Duration.zero;
    final reading = around.copyWith(
      size: page,
      padding: beside || !open ? null : around.padding.copyWith(bottom: 0),
      viewPadding: beside || !open
          ? null
          : around.viewPadding.copyWith(bottom: 0),
    );
    return ColoredBox(
      color: open ? look.paper : Colors.transparent,
      child: Stack(
        fit: StackFit.expand,
        children: [
          AnimatedPositionedDirectional(
            duration: time,
            curve: curve,
            onEnd: () => _moving = false,
            start: 0,
            top: 0,
            width: page.width,
            height: page.height,
            child: Listener(
              onPointerDown: open ? (_) => _turnToPage(hub) : null,
              child: MediaQuery(
                data: reading,
                child: PageSpread(
                  two: open ? beside && room.spreadBesideTalk : beside,
                  child: PhoneQuestionSlot(
                    null,
                    passage: open ? passage : null,
                    child: child,
                  ),
                ),
              ),
            ),
          ),
          AnimatedPositionedDirectional(
            duration: time,
            curve: curve,
            end: open || !beside ? inset : -panel.width - inset,
            bottom: open || beside ? foot : -panel.height - inset,
            width: panel.width,
            height: panel.height,
            child: hub == null
                ? const SizedBox.shrink()
                : CallbackShortcuts(
                    bindings: {
                      if (widget.find case final find?)
                        for (final command in [true, false])
                          SingleActivator(
                            LogicalKeyboardKey.keyF,
                            meta: command,
                            control: !command,
                          ): find,
                    },
                    child: _Panel(hub, panel, leave, look.tone),
                  ),
          ),
        ],
      ),
    );
  }

  static double _top(MediaQueryData around) =>
      around.viewPadding.top > 0 ? around.viewPadding.top : WideRoom.inset;
}

class _Panel extends StatelessWidget {
  const _Panel(this.hub, this.size, this.leave, this.tone);
  final Tones tone;
  final ChatHub hub;
  final Size size;
  final VoidCallback leave;

  static const _radius = 30.0;

  @override
  Widget build(BuildContext context) {
    final shape = RoundedSuperellipseBorder(
      borderRadius: BorderRadius.circular(_radius),
      side: BorderSide(color: tone.ink.withValues(alpha: .13), width: .7),
    );
    return DecoratedBox(
      decoration: ShapeDecoration(
        shape: shape,
        shadows: const [
          BoxShadow(
            color: Color(0x4d000000),
            blurRadius: 36,
            offset: Offset(0, 10),
          ),
        ],
      ),
      child: DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: ShapeDecoration(shape: shape),
        child: ClipRSuperellipse(
          borderRadius: BorderRadius.circular(_radius),
          child: MediaQuery(
            data: MediaQuery.of(context).copyWith(
              size: size,
              padding: EdgeInsets.zero,
              viewPadding: EdgeInsets.zero,
            ),
            child: LeaveTalk(
              leave,
              child: ToneScope(
                tone,
                child: Theme(
                  data: readerTheme(tone, phone: true),
                  child: ChatRoute.within(hub, leave: leave),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
