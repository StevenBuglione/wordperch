import 'package:material_ui/material_ui.dart';

String _inLanguage(
  String label,
  MaterialLocalizations opened,
  MaterialLocalizations now,
) {
  if (label == opened.closeButtonLabel) return now.closeButtonLabel;
  if (label == opened.modalBarrierDismissLabel) {
    return now.modalBarrierDismissLabel;
  }
  if (label == opened.scrimLabel) return now.scrimLabel;
  return label;
}

mixin SpokenBarrier<T> on ModalRoute<T> {
  MaterialLocalizations? _opened, _now;

  @override
  String? get barrierLabel => switch ((super.barrierLabel, _opened, _now)) {
    (final label?, final opened?, final now?) => _inLanguage(
      label,
      opened,
      now,
    ),
    (final label, _, _) => label,
  };

  @override
  Widget buildModalBarrier() => Builder(
    builder: (context) {
      final now = MaterialLocalizations.of(context);
      _opened ??= now;
      _now = now;
      return super.buildModalBarrier();
    },
  );
}

class _Dialog<T> extends DialogRoute<T> with SpokenBarrier<T> {
  _Dialog({
    required super.context,
    required super.builder,
    required super.themes,
    required super.barrierColor,
    required super.barrierDismissible,
  }) : super(traversalEdgeBehavior: TraversalEdgeBehavior.closedLoop);
}

class SpokenPanelRoute<T> extends RawDialogRoute<T> with SpokenBarrier<T> {
  SpokenPanelRoute({
    required super.pageBuilder,
    required super.barrierLabel,
    required super.barrierColor,
    required super.transitionDuration,
    super.transitionBuilder,
    super.settings,
  });
}

class _Sheet<T> extends ModalBottomSheetRoute<T> with SpokenBarrier<T> {
  _Sheet({
    required super.builder,
    required super.capturedThemes,
    required super.barrierLabel,
    required super.barrierOnTapHint,
    required super.modalBarrierColor,
    required super.isScrollControlled,
    required super.useSafeArea,
    required super.enableDrag,
    required super.showDragHandle,
    super.constraints,
    super.elevation,
    super.shape,
    super.clipBehavior,
    super.backgroundColor,
    super.sheetAnimationStyle,
    super.settings,
  });

  @override
  String? get barrierOnTapHint => switch (_now) {
    final now? => now.scrimOnTapHint(now.bottomSheetLabel),
    null => super.barrierOnTapHint,
  };
}

Future<T?> showSpokenDialog<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  bool barrierDismissible = true,
  Color? barrierColor,
}) {
  final navigator = Navigator.of(context, rootNavigator: true);
  return navigator.push(
    _Dialog<T>(
      context: context,
      builder: builder,
      themes: InheritedTheme.capture(from: context, to: navigator.context),
      barrierColor:
          barrierColor ??
          DialogTheme.of(context).barrierColor ??
          Theme.of(context).dialogTheme.barrierColor ??
          Colors.black54,
      barrierDismissible: barrierDismissible,
    ),
  );
}

Future<T?> showSpokenPanel<T>({
  required BuildContext context,
  required RoutePageBuilder pageBuilder,
  required String barrierLabel,
  required Color barrierColor,
  required Duration transitionDuration,
  RouteTransitionsBuilder? transitionBuilder,
  RouteSettings? routeSettings,
  bool useRootNavigator = true,
}) => Navigator.of(context, rootNavigator: useRootNavigator).push(
  SpokenPanelRoute<T>(
    pageBuilder: pageBuilder,
    barrierLabel: barrierLabel,
    barrierColor: barrierColor,
    transitionDuration: transitionDuration,
    transitionBuilder: transitionBuilder,
    settings: routeSettings,
  ),
);

Future<T?> showSpokenSheet<T>({
  required BuildContext context,
  required WidgetBuilder builder,
  required Color barrierColor,
  required bool useSafeArea,
  required bool enableDrag,
  required AnimationStyle sheetAnimationStyle,
  BoxConstraints? constraints,
  ShapeBorder? shape,
  Clip? clipBehavior,
  Color? backgroundColor,
  RouteSettings? routeSettings,
}) {
  final navigator = Navigator.of(context, rootNavigator: true);
  final words = MaterialLocalizations.of(context);
  return navigator.push(
    _Sheet<T>(
      builder: builder,
      capturedThemes: InheritedTheme.capture(
        from: context,
        to: navigator.context,
      ),
      barrierLabel: words.scrimLabel,
      barrierOnTapHint: words.scrimOnTapHint(words.bottomSheetLabel),
      modalBarrierColor: barrierColor,
      isScrollControlled: true,
      useSafeArea: useSafeArea,
      enableDrag: enableDrag,
      showDragHandle: false,
      constraints: constraints,
      elevation: 0,
      shape: shape,
      clipBehavior: clipBehavior,
      backgroundColor: backgroundColor,
      sheetAnimationStyle: sheetAnimationStyle,
      settings: routeSettings,
    ),
  );
}
