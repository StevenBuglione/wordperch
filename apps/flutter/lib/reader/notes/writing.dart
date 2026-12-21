import 'package:cupertino_ui/cupertino_ui.dart'
    show
        CupertinoPageRoute,
        CupertinoAlertDialog,
        CupertinoDialogAction,
        showCupertinoDialog;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';

bool phoneWriting(BuildContext context) {
  final display = displayOf(context);
  return display.readerChrome;
}

Future<bool?> showWriting(
  BuildContext context,
  Widget page, {
  ReaderLocation? location,
  bool history = false,
  double? sheetHeight,
}) {
  if (!phoneWriting(context)) {
    return showPage<bool>(context, page, location: location);
  }
  final settings = RouteSettings(arguments: location);
  final reduced = MediaQuery.disableAnimationsOf(context);
  if (!reduced && sheetHeight != null && !history) {
    return Navigator.of(context).push<bool>(
      PageRouteBuilder<bool>(
        settings: settings,
        fullscreenDialog: true,
        transitionDuration: const Duration(milliseconds: 360),
        reverseTransitionDuration: const Duration(milliseconds: 290),
        pageBuilder: (_, _, _) => page,
        transitionsBuilder: (context, animation, _, child) {
          final h = MediaQuery.sizeOf(context).height;
          final closing = animation.status == AnimationStatus.reverse;
          final distance = closing ? h : (h - sheetHeight).clamp(0.0, h);
          final t =
              (closing ? Curves.easeOutCubic.flipped : Curves.easeOutCubic)
                  .transform(animation.value);
          return Transform.translate(
            offset: Offset(0, distance * (1 - t)),
            child: ClipRRect(
              borderRadius: BorderRadius.vertical(
                top: Radius.circular((32 * (1 - t) * 6).clamp(0, 32)),
              ),
              clipBehavior: t == 1 ? Clip.none : Clip.antiAlias,
              child: child,
            ),
          );
        },
      ),
    );
  }
  return Navigator.of(context).push<bool>(
    reduced
        ? PageRouteBuilder<bool>(
            settings: settings,
            transitionDuration: Duration.zero,
            reverseTransitionDuration: Duration.zero,
            pageBuilder: (_, _, _) => page,
          )
        : CupertinoPageRoute<bool>(
            settings: settings,
            fullscreenDialog: !history,
            builder: (_) => page,
          ),
  );
}

Future<bool> writingDecision(
  BuildContext context, {
  required String title,
  required String accept,
  required String cancel,
  String? message,
  bool destructive = false,
}) async {
  final result = await showCupertinoDialog<bool>(
    context: context,
    builder: (c) => CupertinoAlertDialog(
      title: Text(title),
      content: message == null ? null : Text(message),
      actions: [
        CupertinoDialogAction(
          isDefaultAction: destructive,
          onPressed: () => Navigator.pop(c, false),
          child: Text(cancel),
        ),
        CupertinoDialogAction(
          isDestructiveAction: destructive,
          isDefaultAction: !destructive,
          onPressed: () => Navigator.pop(c, true),
          child: Text(accept),
        ),
      ],
    ),
  );
  return result == true;
}

class WritingQuote extends StatelessWidget {
  const WritingQuote(
    this.quote, {
    this.limit,
    this.prominent = false,
    super.key,
  });
  final bool prominent;
  final String quote;
  final int? limit;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final style = type(
      17,
      book: true,
      height: 1.36,
      color: prominent ? tones.ink : tones.secondary,
    );
    return Container(
      padding: const EdgeInsetsDirectional.only(start: 13),
      decoration: BoxDecoration(
        border: BorderDirectional(
          start: BorderSide(color: GlassSurface.selection(context), width: 3),
        ),
      ),
      child: limit == null
          ? SelectableText(quote, style: style)
          : Text(
              quote,
              style: style,
              maxLines: limit,
              overflow: TextOverflow.ellipsis,
            ),
    );
  }
}

class WritingHistory extends StatelessWidget {
  const WritingHistory(this.child, {super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final title = context.words.clientVersionHistory;
    if (!phoneWriting(context)) return Subpage(title, child);
    return Scaffold(
      backgroundColor: Tones.of(context).canvas,
      body: SafeArea(
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 5, 16, 6),
              child: Row(
                children: [
                  GlassSurface(
                    child: circle(
                      context.words.commonBack,
                      Icons.arrow_back_ios_new,
                      () => Navigator.maybePop(context),
                      flat: true,
                    ),
                  ),
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: text(
                        title,
                        17,
                        weight: FontWeight.w600,
                        lines: 2,
                        align: TextAlign.center,
                      ),
                    ),
                  ),
                  const SizedBox(width: 44),
                ],
              ),
            ),
            Expanded(child: child),
          ],
        ),
      ),
    );
  }
}
