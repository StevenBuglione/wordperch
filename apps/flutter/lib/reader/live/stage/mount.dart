import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/haptics.dart';
import '../../../ui/stage/look.dart';
import '../../i18n/language.dart';
import '../../voice/live.dart';
import '../live_book.dart';
import '../slots.dart';
import '../talk.dart';
import 'scene.dart';

const _seat = Size(44, 40);

LiveSlots stageSlots() => LiveSlots(
  stage: (context, talk, room) => LiveArea(talk, room),
  presence: (context, talk) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    onTap: () => _interrupt(talk),
    child: SizedBox.fromSize(key: talk.stage.seat, size: _seat),
  ),
);

void _interrupt(LiveTalk talk) {
  if (talk.phase != LivePhase.speaking) return;
  Haptics.press();
  talk.interrupt();
}

class LiveArea extends StatelessWidget {
  const LiveArea(this.talk, this.room, {super.key});
  final LiveTalk talk;
  final LiveRoom room;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: talk.stage,
    builder: (context, _) =>
        LayoutBuilder(builder: (context, box) => _whole(context, box.biggest)),
  );

  Rect? _place(BuildContext context) {
    final seat = talk.stage.seat.currentContext?.findRenderObject();
    final own = context.findRenderObject();
    if (seat is! RenderBox || own is! RenderBox) return null;
    if (!seat.hasSize || !seat.attached || !own.attached) return null;
    return seat.localToGlobal(Offset.zero, ancestor: own.parent) & seat.size;
  }

  Widget _whole(BuildContext context, Size size) {
    final run = talk.stage;
    final small = run.opened;
    final tall = small ? _seat.height : (size.height * .34).clamp(88.0, 320.0);
    final title = talk.desk.bookTitle;
    final seat = _place(context);
    final center = small
        ? seat?.center ??
              Offset(size.width / 2 - 60, size.height - room.bottom + 36)
        : Offset(size.width / 2, size.height * .4);
    return Stack(
      fit: StackFit.expand,
      children: [
        Positioned(
          left: 32,
          right: 32,
          top: size.height * .4 + size.height * .17 + 30,
          child: ExcludeSemantics(
            excluding: small,
            child: AnimatedOpacity(
              opacity: small || talk.problem != null ? 0 : 1,
              duration: motion(context, 260),
              child: text(
                title == null
                    ? context.words.composerAskAnything
                    : context.words.composerAskAbout(title),
                24,
                weight: FontWeight.w600,
                height: 1.25,
                tracking: -.5,
                align: TextAlign.center,
              ),
            ),
          ),
        ),
        Positioned.fill(
          top: room.top,
          bottom: room.bottom,
          child: IgnorePointer(
            ignoring: !small,
            child: AnimatedOpacity(
              opacity: small ? room.shown : 0,
              duration: motion(context, 420),
              child: LiveScene(
                run: run,
                look: StageLook.from(Tones.of(context), room.tint),
                captions: talk.captions,
                open: talk.readBook,
              ),
            ),
          ),
        ),
        TweenAnimationBuilder<Rect?>(
          tween: RectTween(
            end: Rect.fromCenter(
              center: center,
              width: tall * LiveBook.ratio,
              height: tall,
            ),
          ),
          duration: motion(context, 760),
          curve: StageLook.settle,
          builder: (context, at, _) => Positioned.fromRect(
            rect: at!,
            child: IgnorePointer(
              ignoring: small,
              child: AnimatedOpacity(
                opacity: small && seat == null ? 0 : 1,
                duration: motion(context, 160),
                child: GestureDetector(
                  onTap: () => _interrupt(talk),
                  child: LiveBook(
                    talk.motion,
                    tint: room.tint,
                    height: at.height,
                    presence: small ? 0 : room.shown,
                    cover: room.cover,
                  ),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
