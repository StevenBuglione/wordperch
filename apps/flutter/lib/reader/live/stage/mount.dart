import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/haptics.dart';
import '../../../ui/settling_text.dart';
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

class LiveArea extends StatefulWidget {
  const LiveArea(this.talk, this.room, {super.key});
  final LiveTalk talk;
  final LiveRoom room;

  @override
  State<LiveArea> createState() => _LiveAreaState();
}

class _LiveAreaState extends State<LiveArea> {
  late bool turned = widget.talk.stage.opened;

  LiveTalk get talk => widget.talk;
  LiveRoom get room => widget.room;

  Rect? _seated(BuildContext context) {
    final seat = talk.stage.seat.currentContext?.findRenderObject();
    final own = context.findRenderObject();
    if (seat is! RenderBox || own is! RenderBox) return null;
    if (!seat.attached || !own.attached || !seat.hasSize) return null;
    return seat.localToGlobal(Offset.zero, ancestor: own.parent) & seat.size;
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: talk.stage,
    builder: (context, _) =>
        LayoutBuilder(builder: (context, box) => _whole(context, box.biggest)),
  );

  Widget _whole(BuildContext context, Size size) {
    final run = talk.stage;
    final small = run.opened;
    if (!small) turned = false;
    turned |=
        small && run.show.moments.isEmpty && run.show.live?.kind == 'Edge';
    final seat = _seated(context);
    final tall = (size.height * .34).clamp(88.0, 320.0);
    final large = Rect.fromCenter(
      center: Offset(size.width / 2, size.height * .39),
      width: tall * LiveBook.ratio,
      height: tall,
    );
    final rest = Rect.fromCenter(
      center: seat?.center ?? Offset(size.width / 2 - 70, size.height * .8),
      width: _seat.height * LiveBook.ratio,
      height: _seat.height,
    );
    final still = MediaQuery.disableAnimationsOf(context);
    return Stack(
      fit: StackFit.expand,
      children: [
        Positioned(
          left: 32,
          right: 32,
          top: large.bottom + 32,
          child: IgnorePointer(
            child: AnimatedOpacity(
              opacity: small || talk.problem != null ? 0 : room.shown,
              duration: motion(context, 260),
              child: _first(context),
            ),
          ),
        ),
        Positioned.fill(
          top: room.top + 6,
          bottom: room.bottom,
          child: IgnorePointer(
            ignoring: !small,
            child: AnimatedOpacity(
              opacity: small ? room.shown : 0,
              duration: turned ? Duration.zero : motion(context, 420),
              child: LiveScene(
                run: run,
                look: StageLook.from(Tones.of(context), room.tint),
                captions: talk.captions,
                open: talk.readBook,
                cover: room.cover,
                book: large.translate(0, -room.top - 6),
              ),
            ),
          ),
        ),
        TweenAnimationBuilder<Rect?>(
          tween: RectTween(end: small ? rest : large),
          duration: turned || still
              ? Duration.zero
              : const Duration(milliseconds: 760),
          curve: StageLook.settle,
          builder: (context, at, _) => Positioned.fromRect(
            rect: at!,
            child: IgnorePointer(
              ignoring: small,
              child: TweenAnimationBuilder<double>(
                key: ValueKey(turned),
                tween: Tween(begin: turned ? 0 : 1, end: 1),
                duration: motion(context, turned ? 1500 : 0),
                curve: const Interval(.55, 1),
                builder: (context, seen, child) => Opacity(
                  opacity: small && seat == null ? 0 : seen,
                  child: child,
                ),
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

  Widget _first(BuildContext context) {
    final asked = talk.stage.reader?.text ?? '';
    final title = talk.desk.bookTitle;
    final style = type(
      26,
      weight: FontWeight.w600,
      color: Tones.of(context).ink,
      height: 1.22,
      tracking: -.6,
      optical: true,
    );
    if (asked.isNotEmpty) {
      return SettlingText(asked, style: style, align: WrapAlignment.center);
    }
    return Text(
      title == null
          ? context.words.composerAskAnything
          : context.words.composerAskAbout(title),
      textAlign: TextAlign.center,
      style: style,
    );
  }
}
