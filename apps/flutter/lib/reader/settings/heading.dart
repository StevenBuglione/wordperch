import 'dart:math' as math;

import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoSliverRefreshControl;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/clear_top.dart';
import '../../ui/full_sheet.dart';
import '../../ui/riding_title.dart';
import '../../ui/said_afresh.dart';
import '../../ui/small_title.dart';
import '../../ui/spoken_turn.dart';
import '../../ui/top_middle.dart';
import '../../ui/top_row.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import '../wide/beside.dart';
import '../wide/column.dart';
import '../wide/nested.dart';
import 'fresh.dart';
import 'pane.dart';
import 'route.dart';

Future<T?> openPreference<T>(
  BuildContext context,
  Widget page, {
  ReaderLocation? location,
}) {
  if (!displayOf(context).mobile) {
    return showPage<T>(context, page, location: location);
  }
  final route = ModalRoute.of(context);
  final sheet = route is SettingsDetail && route.sheet;
  final shown = sheet || SettingsPane.of(context) != null
      ? page
      : CollectionDock.beside(context, page);
  return Navigator.of(context).push<T>(
    SettingsDetail<T>(
      builder: (_) => shown,
      sheet: sheet,
      reduced: MediaQuery.disableAnimationsOf(context),
      settings: RouteSettings(arguments: location),
    ),
  );
}

class PreferencePage extends StatelessWidget {
  const PreferencePage(
    this.title,
    this.content, {
    this.actions = const [],
    this.underHeader = false,
    super.key,
  });

  PreferencePage.flowing(
    this.title,
    WidgetBuilder content, {
    this.actions = const [],
    super.key,
  }) : underHeader = true,
       content = Builder(builder: content);

  final String title;
  final Widget content;
  final bool underHeader;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).mobile) {
      return Subpage((_) => title, content, actions: actions);
    }
    final header = SettingsHeading(title, actions: actions);
    return BesideGround(
      Scaffold(
        backgroundColor: BesideList.of(context) == null
            ? preferenceBackground(context)
            : Colors.transparent,
        body: underHeader
            ? UnderHeading(header, content)
            : SafeArea(
                bottom: false,
                child: Column(
                  children: [
                    header,
                    Expanded(child: content),
                  ],
                ),
              ),
      ),
    );
  }
}

class UnderHeading extends StatelessWidget {
  const UnderHeading(this.header, this.child, {super.key});
  final SettingsHeading header;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final status = MediaQuery.paddingOf(context).top;
    return SafeArea(
      top: false,
      bottom: false,
      child: RidingTitles(
        child: Stack(
          fit: StackFit.expand,
          children: [
            SpokenTurn(
              1,
              child: _Room(
                status + header.room(context),
                child: MediaQuery.removePadding(
                  context: context,
                  removeTop: true,
                  removeLeft: true,
                  removeRight: true,
                  child: ClearTop(
                    clock: SettingsPane.of(context)?.clock ?? status,
                    child: child,
                  ),
                ),
              ),
            ),
            Positioned(
              top: status,
              left: 0,
              right: 0,
              child: SpokenTurn(0, child: header),
            ),
          ],
        ),
      ),
    );
  }
}

class UnderFloating extends StatefulWidget {
  const UnderFloating(this.header, this.child, {this.floats = true, super.key});
  final Widget header, child;
  final bool floats;

  @override
  State<UnderFloating> createState() => _UnderFloatingState();
}

class _UnderFloatingState extends State<UnderFloating> {
  final _kept = GlobalKey();

  @override
  Widget build(BuildContext context) {
    final child = SaidAfresh(key: _kept, child: widget.child);
    if (!widget.floats) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          widget.header,
          Expanded(child: child),
        ],
      );
    }
    final status = math.max(
      MediaQuery.paddingOf(context).top,
      PhoneChrome.statusOf(context),
    );
    return RidingTitles(
      child: Scaffold(
        primary: false,
        backgroundColor: Colors.transparent,
        extendBodyBehindAppBar: true,
        resizeToAvoidBottomInset: false,
        appBar: PreferredSize(
          preferredSize: Size.fromHeight(
            MediaQuery.sizeOf(context).height * 2 / 3,
          ),
          child: SpokenTurn(0, child: widget.header),
        ),
        body: Builder(
          builder: (context) => SpokenTurn(
            1,
            child: _Room(
              MediaQuery.paddingOf(context).top,
              child: MediaQuery.removePadding(
                context: context,
                removeTop: true,
                child: ClearTop(clock: status, child: child),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Room extends InheritedWidget {
  const _Room(this.height, {required super.child});
  final double height;

  @override
  bool updateShouldNotify(_Room old) => old.height != height;
}

class HeadingRoom extends StatelessWidget {
  const HeadingRoom({super.key});

  static EdgeInsets inset(BuildContext context) => EdgeInsets.only(
    top: context.dependOnInheritedWidgetOfExactType<_Room>()?.height ?? 0,
  );

  @override
  Widget build(BuildContext context) => SizedBox(height: inset(context).top);
}

class PhoneSettingsPage extends StatelessWidget {
  const PhoneSettingsPage(
    this.title,
    this.groups, {
    this.sheet = false,
    this.pictured = false,
    this.leading,
    this.actions = const [],
    super.key,
  });
  final String title;
  final List<Widget> groups;
  final bool sheet, pictured;
  final Widget? leading;
  final List<Widget> actions;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final short = d.short;
    final paned = SettingsPane.holds(context);
    final edge = d.roomy && !paned && !SettingsForm.holds(context)
        ? math.max(16.0, (d.w - 760) / 2)
        : 16.0;
    final base = preferenceBackground(context, sheet: sheet);
    return Scaffold(
      backgroundColor: base,
      body: UnderHeading(
        SettingsHeading(
          title,
          inSheet: sheet,
          leading: leading,
          actions: actions,
        ),
        CustomScrollView(
          physics: const BouncingScrollPhysics(
            parent: AlwaysScrollableScrollPhysics(),
          ),
          slivers: [
            const SliverToBoxAdapter(child: HeadingRoom()),
            if (FreshScope.of(context) case final fresh?)
              CupertinoSliverRefreshControl(onRefresh: fresh.refresh),
            SliverPadding(
              padding: EdgeInsets.fromLTRB(
                edge,
                short || pictured || paned
                    ? 10
                    : sheet
                    ? 30
                    : 18,
                edge,
                12 + MediaQuery.paddingOf(context).bottom,
              ),
              sliver: SliverToBoxAdapter(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: groups,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class SettingsHeading extends StatelessWidget {
  const SettingsHeading(
    this.title, {
    this.inSheet = false,
    this.leading,
    this.actions = const [],
    super.key,
  });
  final String title;
  final bool inSheet;
  final Widget? leading;
  final List<Widget> actions;

  Widget _back(BuildContext context, String label) {
    if (SettingsPane.startsAt(context)) return const SizedBox(width: 44);
    final form =
        SettingsForm.holds(context) &&
        ModalRoute.of(context) is! SettingsDetail;
    final button = GlassSurface(
      child: circle(
        form ? context.words.commonClose : label,
        form ? Icons.close_rounded : Icons.arrow_back_ios_new,
        () => Navigator.maybePop(context),
        flat: true,
      ),
    );
    if (ModalRoute.of(context) is! SettingsDetail ||
        MediaQuery.disableAnimationsOf(context)) {
      return button;
    }
    return Hero(
      tag: SettingsHeading,
      transitionOnUserGestures: true,
      child: button,
    );
  }

  Widget _label(BuildContext context) {
    final name = text(
      title,
      17,
      weight: FontWeight.w600,
      tracking: -.12,
      color: Tones.of(context).barInk,
      lines: 2,
      optical: true,
      align: TextAlign.center,
    );
    final label = BarTitle(
      title.contains(' ')
          ? name
          : FittedBox(fit: BoxFit.scaleDown, child: name),
    );
    final route = ModalRoute.of(context);
    if (route is! SettingsDetail || route.reduced) return label;
    return FadeTransition(
      opacity: route.secondaryAnimation!.drive(
        Tween<double>(begin: 1, end: 0).chain(
          CurveTween(curve: const Interval(0, .25, curve: Curves.easeOut)),
        ),
      ),
      child: label,
    );
  }

  static const _start = 56.0;

  bool _framed(BuildContext context) =>
      SettingsPane.of(context) == null && WideBody.of(context) != null;

  bool _lowered(BuildContext context) {
    final middle = TopMiddle.of(context);
    if (middle == 0 || !_framed(context)) return false;
    final side = WideColumn.side(context);
    final width = MediaQuery.sizeOf(context).width - 2 * side;
    final painter = TextPainter(
      text: TextSpan(
        text: title,
        style: type(17, optical: true, weight: FontWeight.w600, tracking: -.12),
      ),
      textScaler: MediaQuery.textScalerOf(
        context,
      ).clamp(maxScaleFactor: BarTitle.usual),
      textDirection: Directionality.of(context),
    )..layout();
    final long = painter.width;
    painter.dispose();
    return long > TopMiddle.beside(width, middle) - _start;
  }

  bool _paned(BuildContext context) => !inSheet && SettingsPane.holds(context);

  double room(BuildContext context) => _paned(context)
      ? TopRow.height(context) + _above + 8
      : height(context) + (_lowered(context) ? 32 : 0);

  static const _above = 6.0;

  Widget _besideList(BuildContext context) => GlassGroup(
    child: Container(
      height: room(context),
      alignment: Alignment.topCenter,
      padding: const EdgeInsets.fromLTRB(
        PanePlace.edge,
        _above,
        PanePlace.edge,
        0,
      ),
      child: BarRow(
        height: TopRow.height(context),
        leading: SettingsPane.startsAt(context)
            ? null
            : _back(context, context.words.commonBack),
        large: RidingTitle(
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: Semantics(
              header: true,
              child: PhoneTitle(title, landscape: false),
            ),
          ),
        ),
        title: SettledTitle(SmallTitle(title, shrinks: true)),
        trailing: actions.isEmpty
            ? null
            : Row(mainAxisSize: MainAxisSize.min, children: actions),
      ),
    ),
  );

  Widget _besideTabs(BuildContext context) {
    final lowered = _lowered(context);
    final name = lowered ? RidingTitle(_label(context)) : _label(context);
    return GlassGroup(
      child: Container(
        height: room(context),
        alignment: Alignment.topCenter,
        padding: EdgeInsets.symmetric(
          horizontal: WideColumn.side(context),
        ).copyWith(top: 8),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            BarRow(
              leading: inSheet
                  ? null
                  : leading ?? _back(context, context.words.commonBack),
              title: lowered ? const SizedBox.shrink() : name,
              trailing: actions.isEmpty
                  ? null
                  : Row(mainAxisSize: MainAxisSize.min, children: actions),
            ),
            if (lowered)
              Expanded(
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  child: name,
                ),
              ),
          ],
        ),
      ),
    );
  }

  static double height(BuildContext context) {
    final regular = displayOf(context).short
        ? 52.0
        : FullSheet.holds(context)
        ? 76.0
        : 68.0;
    return MediaQuery.textScalerOf(context).scale(20) > 26
        ? regular + 16
        : regular;
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    if (_paned(context)) return _besideList(context);
    final framed = _framed(context);
    if (framed && TopMiddle.of(context) > 0) return _besideTabs(context);
    return SizedBox(
      height: room(context),
      child: GlassGroup(
        child: Padding(
          padding: EdgeInsets.symmetric(
            horizontal: framed ? WideColumn.side(context) : 16,
          ),
          child: Row(
            children: [
              if (inSheet)
                const SizedBox(width: 44)
              else
                leading ?? _back(context, w.commonBack),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 8),
                  child: _label(context),
                ),
              ),
              if (inSheet)
                GlassSurface(
                  child: circle(
                    w.commonClose,
                    Icons.close_rounded,
                    () => Navigator.maybePop(context),
                    flat: true,
                  ),
                )
              else if (actions.isNotEmpty)
                ...actions
              else
                const SizedBox(width: 44),
            ],
          ),
        ),
      ),
    );
  }
}
