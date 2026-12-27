import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../i18n/language.dart';
import '../foot.dart';
import '../side.dart';
import 'cards.dart';
import 'desk.dart';
import 'keys.dart';
import 'line.dart';

typedef PauseTime = ({double place, double at, String gone, String left});

class PauseView extends StatelessWidget {
  const PauseView(
    this.desk, {
    required this.open,
    required this.picture,
    required this.lead,
    required this.title,
    required this.time,
    this.mark = gold,
    this.here,
    this.paused = true,
    this.heard = false,
    super.key,
  });
  final bool paused, heard;
  final PauseDesk desk;
  final Animation<double> open;
  final Widget picture;
  final String? lead;
  final String title;
  final PauseTime time;
  final Color mark;
  final String? here;

  static const area = Rect.fromLTRB(TvSide.edge, 92, 1306, 664);
  static const _title = 750.0, _line = 868.0, _pills = 960.0;
  static const _raised = 696.0, _panel = 800.0, _below = 1080.0;

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: Stack(
      fit: StackFit.expand,
      children: [
        picture,
        PauseArrives(
          open,
          from: const Offset(0, 46),
          after: .34,
          child: AnimatedOpacity(
            opacity: TvShown.of(context) ? 0 : 1,
            duration: motion(context, 220),
            child: MediaQuery.withClampedTextScaling(
              maxScaleFactor: 1.3,
              child: _controls(context),
            ),
          ),
        ),
      ],
    ),
  );

  Widget _controls(BuildContext context) {
    final up = desk.panel != null;
    Widget here(double top, double height, Widget child) => AnimatedPositioned(
      duration: motion(context, 320),
      curve: Curves.easeOutCubic,
      left: TvSide.edge,
      right: TvSide.edge,
      top: top,
      height: height,
      child: child,
    );
    Widget seen(Widget child, {required bool on}) => ExcludeSemantics(
      excluding: !on,
      child: IgnorePointer(
        ignoring: !on,
        child: AnimatedOpacity(
          opacity: on ? 1 : 0,
          duration: motion(context, on ? 260 : 160),
          child: child,
        ),
      ),
    );
    final extras = !desk.stepping && !desk.quiet;
    return Stack(
      children: [
        here(
          up ? _title - 78 : _title - 18,
          118,
          seen(
            _Heading(lead, title, extras ? desk : null, desk.buttons),
            on: !up,
          ),
        ),
        here(
          up ? _line - 60 : _line,
          PauseLine.tall,
          seen(
            PauseLine(
              place: time.place,
              at: time.at,
              gone: time.gone,
              left: time.left,
              lit: desk.onLine && !desk.quiet,
              mark: mark,
              paused: paused,
            ),
            on: !up,
          ),
        ),
        here(
          up ? _raised : _pills,
          PausePill.tall,
          seen(_row(context), on: extras),
        ),
        here(
          _pills,
          PausePill.tall,
          seen(_Hint(heard, this.here), on: desk.stepping),
        ),
        here(
          up ? _panel : _below,
          PauseStrip.tall,
          seen(
            desk.panel == null ? const SizedBox.shrink() : _Panel(desk),
            on: up,
          ),
        ),
      ],
    );
  }

  Widget _row(BuildContext context) => FittedBox(
    fit: BoxFit.scaleDown,
    alignment: Alignment.centerLeft,
    child: Row(
      spacing: 18,
      children: [
        for (final (i, one) in desk.panels.indexed)
          PauseSpot(
            one.name,
            lit: desk.part == PausePart.pills && desk.panel == one,
            chosen: desk.panel == one,
            run: () => desk.point(PausePart.pills, i),
            child: PausePill(
              one.name,
              lit: desk.part == PausePart.pills && desk.panel == one,
              chosen: desk.panel == one,
            ),
          ),
      ],
    ),
  );
}

class PauseArrives extends StatelessWidget {
  const PauseArrives(
    this.open, {
    required this.from,
    required this.after,
    required this.child,
    super.key,
  });
  final Animation<double> open;
  final Offset from;
  final double after;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: open,
    child: RepaintBoundary(child: child),
    builder: (_, child) {
      final part = ((open.value - after) / (1 - after)).clamp(0.0, 1.0);
      final shown = Curves.easeOutCubic.transform(part);
      return Opacity(
        opacity: shown,
        child: Transform.translate(offset: from * (1 - shown), child: child),
      );
    },
  );
}

class PauseSpot extends StatelessWidget {
  const PauseSpot(
    this.name, {
    required this.lit,
    required this.run,
    required this.child,
    this.chosen = false,
    super.key,
  });
  final String name;
  final bool lit, chosen;
  final VoidCallback run;
  final Widget child;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    focused: lit,
    selected: chosen ? true : null,
    liveRegion: lit,
    label: name,
    excludeSemantics: true,
    onTap: run,
    child: GestureDetector(onTap: run, child: child),
  );
}

bool _covered(BuildContext context) =>
    ModalRoute.of(context)?.isCurrent == false;

class _Heading extends StatelessWidget {
  const _Heading(this.lead, this.title, this.desk, this.buttons);
  final String? lead;
  final String title;
  final PauseDesk? desk;
  final List<PauseButton> buttons;

  @override
  Widget build(BuildContext context) {
    final desk = this.desk;
    final lit = desk?.part == PausePart.buttons ? desk!.button : null;
    final covered = _covered(context);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned.fill(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            spacing: 20,
            children: [
              Expanded(child: _names()),
              if (desk != null)
                for (final (i, one) in buttons.indexed)
                  PauseSpot(
                    [one.name, ?one.value].join(', '),
                    lit: lit == i && !covered,
                    run: () => desk.point(PausePart.buttons, i),
                    child: _Placed(
                      desk,
                      i,
                      child: PauseRound(
                        one.icon,
                        symbol: one.symbol,
                        lit: lit == i && !covered,
                        chosen: lit == i && covered,
                      ),
                    ),
                  ),
            ],
          ),
        ),
        if (lit != null && buttons.isNotEmpty && !covered)
          Positioned.fill(
            bottom: PauseRound.tall + 14,
            top: -22,
            child: ExcludeSemantics(
              child: CustomSingleChildLayout(
                delegate: _Above(lit, buttons.length),
                child: text(
                  [buttons[lit].name, ?buttons[lit].value].join('  ·  '),
                  25,
                  weight: FontWeight.w600,
                  lines: 1,
                ),
              ),
            ),
          ),
      ],
    );
  }

  Widget _names() => Column(
    mainAxisAlignment: MainAxisAlignment.end,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      if (lead case final lead?) ...[
        MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.3,
          child: text(lead, 27, weight: FontWeight.w500, lines: 1),
        ),
        gap(2),
      ],
      MediaQuery.withNoTextScaling(
        child: text(
          title,
          54,
          weight: FontWeight.w700,
          tracking: -1.4,
          height: 1.12,
          lines: 1,
        ),
      ),
    ],
  );
}

class _Placed extends StatefulWidget {
  const _Placed(this.desk, this.at, {required this.child});
  final PauseDesk desk;
  final int at;
  final Widget child;

  @override
  State<_Placed> createState() => _PlacedState();
}

class _PlacedState extends State<_Placed> {
  @override
  void initState() {
    super.initState();
    widget.desk.places[widget.at] = context;
  }

  bool _beneath = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final beneath = _covered(context), returns = _beneath && !beneath;
    _beneath = beneath;
    if (!returns || widget.at != widget.desk.button) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.desk.stir();
    });
  }

  @override
  void didUpdateWidget(_Placed old) {
    super.didUpdateWidget(old);
    _leave(old);
    widget.desk.places[widget.at] = context;
  }

  @override
  void dispose() {
    _leave(widget);
    super.dispose();
  }

  void _leave(_Placed from) {
    if (from.desk.places[from.at] == context) from.desk.places.remove(from.at);
  }

  @override
  Widget build(BuildContext context) => widget.child;
}

class _Above extends SingleChildLayoutDelegate {
  const _Above(this.at, this.count);
  final int at, count;

  @override
  BoxConstraints getConstraintsForChild(BoxConstraints constraints) =>
      constraints.loosen();

  @override
  Offset getPositionForChild(Size size, Size child) {
    const step = PauseRound.tall + 20;
    final middle = size.width - PauseRound.tall / 2 - (count - 1 - at) * step;
    return Offset(
      (middle - child.width / 2).clamp(0, size.width - child.width),
      size.height - child.height,
    );
  }

  @override
  bool shouldRelayout(_Above old) => old.at != at || old.count != count;
}

class _Hint extends StatelessWidget {
  const _Hint(this.heard, this.here);
  final bool heard;
  final String? here;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    Widget key(String name, String does) => Row(
      spacing: 14,
      children: [
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(12),
            border: Border.all(
              color: Colors.white.withValues(alpha: .5),
              width: 2,
            ),
          ),
          child: text(name, 24, weight: FontWeight.w600),
        ),
        text(does, 27),
      ],
    );
    return FittedBox(
      fit: BoxFit.scaleDown,
      alignment: Alignment.centerLeft,
      child: Row(
        spacing: 46,
        children: [
          key(
            words.tvPauseKeyOk,
            here ?? (heard ? words.tvPauseListenHere : words.tvPauseReadHere),
          ),
          key(words.tvPauseKeyBack, words.tvPauseGoBack),
        ],
      ),
    );
  }
}

class _Panel extends StatelessWidget {
  const _Panel(this.desk);
  final PauseDesk desk;

  @override
  Widget build(BuildContext context) {
    final panel = desk.panel!;
    final lit = desk.part == PausePart.cards ? desk.card : -1;
    final cards = panel.cards, beside = panel.beside;
    final covered = _covered(context);
    final strip = PauseStrip(
      width: panel.width,
      from: lit < 0 ? panel.first : lit,
      count: cards.length,
      card: (context, i) => PauseSpot(
        cards[i].name,
        lit: i == lit && !covered,
        run: () => desk.point(PausePart.cards, i),
        child: cards[i].face(context, i == lit && !covered),
      ),
    );
    return TweenAnimationBuilder<double>(
      key: ValueKey(panel.id),
      tween: Tween(begin: 0, end: 1),
      duration: motion(context, 260),
      curve: Curves.easeOutCubic,
      builder: (_, value, child) => Opacity(
        opacity: value,
        child: Transform.translate(
          offset: Offset(0, 24 * (1 - value)),
          child: child,
        ),
      ),
      child: beside == null
          ? strip
          : Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 64,
              children: [
                Expanded(child: beside),
                if (cards.isNotEmpty)
                  SizedBox(
                    width:
                        cards.length * (panel.width + PauseStrip.space) -
                        PauseStrip.space,
                    child: strip,
                  ),
              ],
            ),
    );
  }
}
