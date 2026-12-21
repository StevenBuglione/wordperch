import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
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
  return Navigator.of(context).push<T>(
    SettingsDetail<T>(
      builder: (_) => page,
      sheet: route is SettingsDetail && route.sheet,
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
  final String title;
  final Widget content;
  final bool underHeader;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).mobile) {
      return Subpage(title, content, actions: actions);
    }
    final header = SettingsHeading(title, actions: actions);
    return Scaffold(
      backgroundColor: preferenceBackground(context),
      body: SafeArea(
        bottom: false,
        child: underHeader
            ? Stack(
                children: [
                  content,
                  Listener(behavior: HitTestBehavior.opaque, child: header),
                ],
              )
            : Column(
                children: [
                  header,
                  Expanded(child: content),
                ],
              ),
      ),
    );
  }
}

class PhoneSettingsPage extends StatelessWidget {
  const PhoneSettingsPage(
    this.title,
    this.groups, {
    this.sheet = false,
    this.leading,
    this.actions = const [],
    super.key,
  });
  final String title;
  final List<Widget> groups;
  final bool sheet;
  final Widget? leading;
  final List<Widget> actions;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final short = d.short;
    final edge = d.landscapeTablet
        ? (d.w - 732) / 2
        : d.portraitTablet
        ? ((d.w - 644) / 2).clamp(16.0, double.infinity)
        : 16.0;
    final base = preferenceBackground(context, sheet: sheet);
    return Scaffold(
      backgroundColor: base,
      body: SafeArea(
        bottom: false,
        child: Stack(
          children: [
            CustomScrollView(
              physics: const BouncingScrollPhysics(
                parent: AlwaysScrollableScrollPhysics(),
              ),
              slivers: [
                settingsScrollEdge(context, sheet: sheet),
                SliverPadding(
                  padding: EdgeInsets.fromLTRB(
                    edge,
                    short
                        ? 10
                        : sheet
                        ? 36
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
            Listener(
              behavior: HitTestBehavior.opaque,
              child: SettingsHeading(
                title,
                inSheet: sheet,
                leading: leading,
                actions: actions,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

SliverPersistentHeader settingsScrollEdge(
  BuildContext context, {
  bool sheet = false,
}) => SliverPersistentHeader(
  pinned: true,
  delegate: _PinnedHeading(
    preferenceBackground(context, sheet: sheet),
    SettingsHeading.height(context),
  ),
);

class _PinnedHeading extends SliverPersistentHeaderDelegate {
  const _PinnedHeading(this.base, this.height);

  final Color base;
  final double height;
  @override
  double get maxExtent => height;
  @override
  double get minExtent => height;
  @override
  bool shouldRebuild(_PinnedHeading old) =>
      old.base != base || old.height != height;
  @override
  Widget build(
    BuildContext context,
    double shrinkOffset,
    bool overlapsContent,
  ) {
    final tones = Tones.of(context);
    final scrolled = overlapsContent || shrinkOffset > 0;
    final frost =
        scrolled && !AccessScope.opaque(context) && tones != Tones.contrast;
    return ClipRect(
      child: BackdropFilter(
        enabled: frost,
        filter: ui.ImageFilter.blur(sigmaX: 14, sigmaY: 14),
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: frost ? base.withValues(alpha: .75) : base,
            border: scrolled
                ? Border(bottom: BorderSide(color: tones.control, width: .6))
                : null,
          ),
          child: const SizedBox.expand(),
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
    final button = circle(
      label,
      Icons.arrow_back_ios_new,
      () => Navigator.maybePop(context),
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
      20,
      weight: FontWeight.w600,
      tracking: -.12,
      lines: 2,
      align: TextAlign.center,
    );
    final label = Semantics(
      header: true,
      child: title.contains(' ')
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

  static double height(BuildContext context) {
    final regular = displayOf(context).short ? 52.0 : 68.0;
    return MediaQuery.textScalerOf(context).scale(20) > 28
        ? regular + 16
        : regular;
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SizedBox(
      height: height(context),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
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
              circle(
                w.commonClose,
                Icons.close_rounded,
                () => Navigator.maybePop(context),
              )
            else if (actions.isNotEmpty)
              ...actions
            else
              const SizedBox(width: 44),
          ],
        ),
      ),
    );
  }
}
