import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/clear_top.dart';
import '../../ui/faded_glass.dart';
import '../../ui/riding_title.dart';
import '../../ui/top_middle.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import 'arrows.dart';
import 'room.dart';
import 'tabs.dart';

class BesideList extends InheritedWidget {
  const BesideList({required super.child, this.behind, super.key})
    : ended = false;
  const BesideList._ended({required super.child}) : behind = null, ended = true;
  final Widget? behind;
  final bool ended;

  static BesideList? of(BuildContext context) {
    final found = context.dependOnInheritedWidgetOfExactType<BesideList>();
    return found == null || found.ended ? null : found;
  }

  @override
  bool updateShouldNotify(BesideList old) =>
      behind != old.behind || ended != old.ended;
}

class BesideGround extends StatelessWidget {
  const BesideGround(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final beside = BesideList.of(context);
    final edge = PhoneChrome.backgroundOf(context);
    final arriving =
        ModalRoute.of(context)?.animation ?? kAlwaysCompleteAnimation;
    return AnimatedBuilder(
      animation: arriving,
      builder: (context, page) => ClipRect(
        clipBehavior: beside == null || arriving.isCompleted
            ? Clip.none
            : Clip.hardEdge,
        child: page,
      ),
      child: Stack(
        fit: StackFit.expand,
        clipBehavior: Clip.none,
        children: [
          if (beside != null)
            Positioned(
              top: -edge.top,
              bottom: -edge.bottom,
              left: -edge.left,
              right: -edge.right,
              child: ColoredBox(color: Tones.of(context).navigationCanvas),
            ),
          if (beside?.behind case final behind?)
            BesideList._ended(child: behind),
          KeyedSubtree(key: const ValueKey('page'), child: child),
        ],
      ),
    );
  }
}

class ListBeside extends StatelessWidget {
  const ListBeside({
    required this.list,
    required this.page,
    this.behind,
    super.key,
  });
  final Widget list, page;
  final Widget? behind;

  static const _least = 760.0, _apart = 8.0;
  static const under = WideTabs.height + 10;

  static double _letters(BuildContext context) =>
      MediaQuery.textScalerOf(context).scale(17) / 17;

  static bool fits(BuildContext context) =>
      displayOf(context).roomy &&
      MediaQuery.sizeOf(context).width >= _least * _letters(context);

  static double _list(double width, double letters) =>
      (width * .27).clamp(248.0, 320.0) * letters.clamp(1, 1.3);

  static double _from(double width, double letters) =>
      WideRoom.side(width) + UiEdge.page + _list(width, letters) + _apart;

  static double _spare(double width, double from) =>
      WideRoom.side(width) - WideRoom.side(width - from);

  static ({double start, double width}) seat(double width, double letters) {
    final from = _from(width, letters);
    return (start: from, width: width - from - _spare(width, from));
  }

  @override
  Widget build(BuildContext context) {
    final around = MediaQuery.of(context);
    final width = around.size.width;
    final side = WideRoom.side(width);
    final list = _list(width, _letters(context)) + 2 * UiEdge.page;
    final start = side - UiEdge.page;
    final from = _from(width, _letters(context));
    final spare = _spare(width, from);
    final chrome = context.dependOnInheritedWidgetOfExactType<PhoneChrome>();
    final behind = PhoneChrome.backgroundOf(context);
    final middle = TopMiddle.of(context);
    final still =
        middle > 0 &&
        start + list - UiEdge.page + TopMiddle.apart > (width - middle) / 2;
    final drop = middle > 0 ? under : 0.0;
    final leftward = Directionality.of(context) == TextDirection.rtl;
    Widget part(double wide, Widget child, {bool page = false}) => MediaQuery(
      data: around.copyWith(
        size: Size(wide, around.size.height - (page ? drop : 0)),
      ),
      child: PhoneChrome(
        button: null,
        clearance: PhoneChrome.clearanceOf(context),
        status: (chrome?.status ?? 0) + (page ? drop : 0),
        backgroundInsets: page
            ? behind +
                  EdgeInsets.only(
                    left: leftward ? spare : from,
                    right: leftward ? from : spare,
                    top: drop,
                  )
            : EdgeInsets.zero,
        child: OnSharedLight(
          child: StillTop(
            still && !page,
            child: TopMiddle(0, child: FocusTraversalGroup(child: child)),
          ),
        ),
      ),
    );
    return Stack(
      fit: StackFit.expand,
      clipBehavior: Clip.none,
      children: [
        ?this.behind,
        PositionedDirectional(
          start: from,
          end: spare,
          top: drop,
          bottom: 0,
          child: BesideList(
            behind: this.behind,
            child: part(width - from - spare, page, page: true),
          ),
        ),
        if (PhoneChrome.accountOf(context) case final account?)
          PositionedDirectional(
            end: side,
            top: 6,
            height: 48,
            child: Center(child: FloatingControls(child: account)),
          ),
        PositionedDirectional(
          start: start,
          width: list,
          top: 0,
          bottom: 0,
          child: ArrowReach(part(list, this.list), entered: true),
        ),
      ],
    );
  }
}

class ListLine extends StatelessWidget {
  const ListLine(
    this.name, {
    required this.run,
    this.detail,
    this.detailLines = 1,
    this.leading,
    this.trailing,
    this.chosen = false,
    this.hold,
    super.key,
  });
  final String name;
  final String? detail;
  final int detailLines;
  final Widget? leading, trailing;
  final bool chosen;
  final VoidCallback run;
  final VoidCallback? hold;

  static const inset = 10.0;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page - inset),
      child: Semantics(
        selected: chosen,
        child: Press(
          [name, ?detail].join(', '),
          run,
          DecoratedBox(
            decoration: BoxDecoration(
              color: chosen ? tone.ink.withValues(alpha: .11) : null,
              borderRadius: BorderRadius.circular(UiCorner.cell),
            ),
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: inset,
                  vertical: 7,
                ),
                child: Row(
                  spacing: 12,
                  children: [
                    ?leading,
                    Expanded(child: _words(tone)),
                    ?trailing,
                  ],
                ),
              ),
            ),
          ),
          onLongPress: hold,
          radius: UiCorner.cell,
          grow: false,
        ),
      ),
    );
  }

  Widget _words(Tones tone) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(
        name,
        PhoneText.body.size,
        weight: FontWeight.w600,
        tracking: -.35,
        height: 1.22,
        lines: 2,
      ),
      if (detail case final more?) ...[
        gap(1),
        text(
          more,
          PhoneText.second.size,
          color: tone.coverCaption,
          tracking: -.2,
          lines: detailLines,
        ),
      ],
    ],
  );
}

class ListTop extends StatelessWidget {
  const ListTop(this.label, {this.trailing, super.key});
  final String label;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 18, UiEdge.page, 5),
    child: Row(
      children: [
        Expanded(
          child: Semantics(
            container: true,
            header: true,
            child: text(
              label,
              PhoneText.second.size,
              weight: FontWeight.w600,
              color: Tones.of(context).coverCaption,
              tracking: -.2,
            ),
          ),
        ),
        if (trailing case final act?) Semantics(container: true, child: act),
      ],
    ),
  );
}

class ListName extends StatelessWidget {
  const ListName(this.name, {this.back = false, super.key});
  final String name;
  final bool back;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(UiEdge.page, 6, UiEdge.page, 3),
    child: SizedBox(
      height: 48,
      child: Row(
        spacing: 12,
        children: [
          if (back)
            GlassSurface(
              child: circle(
                context.words.commonBack,
                Icons.arrow_back_ios_new,
                () => Navigator.maybePop(context),
                flat: true,
              ),
            ),
          Expanded(
            child: BesideGlass(
              RidingTitle(
                Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    child: Semantics(
                      header: true,
                      child: PhoneTitle(name, landscape: false),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    ),
  );
}
