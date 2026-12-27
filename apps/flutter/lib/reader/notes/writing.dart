import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoPageRoute, CupertinoAlertDialog, showCupertinoDialog;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/dialog_choice.dart';
import '../../ui/readable_text.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../sound_room.dart';
import '../wide/beside.dart';

bool phoneWriting(BuildContext context) {
  final display = displayOf(context);
  return display.readerChrome;
}

Future<bool?> showWriting(
  BuildContext context,
  Widget page, {
  ReaderLocation? location,
  bool history = false,
}) {
  if (!phoneWriting(context)) {
    return showPage<bool>(context, page, location: location);
  }
  final settings = RouteSettings(arguments: location);
  final reduced = MediaQuery.disableAnimationsOf(context);
  return Navigator.of(context).push<bool>(
    reduced
        ? PageRouteBuilder<bool>(
            settings: settings,
            transitionDuration: Duration.zero,
            reverseTransitionDuration: Duration.zero,
            pageBuilder: (_, _, _) => SoundRoom(page),
          )
        : CupertinoPageRoute<bool>(
            settings: settings,
            fullscreenDialog: !history,
            builder: (_) => SoundRoom(page),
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
        DialogChoice(
          isDefaultAction: destructive,
          onPressed: () => Navigator.pop(c, false),
          child: Text(cancel),
        ),
        DialogChoice(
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
          ? ReadableText(quote, style: style)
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
    return BesideGround(
      Scaffold(
        backgroundColor: BesideList.of(context) == null
            ? Tones.of(context).canvas
            : Colors.transparent,
        body: UnderHeading(SettingsHeading(title), child),
      ),
    );
  }
}
