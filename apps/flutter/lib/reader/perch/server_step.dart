import 'package:material_ui/material_ui.dart';

import '../../ui/actions.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/surfaces.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'director.dart';
import 'ghost.dart';
import 'page.dart';
import 'pieces.dart';

class PerchServerStep extends StatelessWidget {
  const PerchServerStep(
    this.director, {
    required this.server,
    required this.busy,
    required this.locked,
    required this.connect,
    required this.retry,
    this.edited,
    this.problem,
    super.key,
  });
  final PerchDirector director;
  final TextEditingController server;
  final bool busy, locked;
  final String? problem;
  final VoidCallback connect, retry;
  final VoidCallback? edited;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PerchPage(
      director,
      step: PerchStep.server,
      title: w.setupConnectTitle,
      subtitle: ExcludeSemantics(child: PerchSubtitle(w.setupConnectTitle)),
      form: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          PerchGroup([
            PerchField(
              director: director,
              controller: server,
              label: w.settingsServerAddress,
              enabled: !busy && !locked,
              keyboard: TextInputType.url,
              action: TextInputAction.go,
              submit: connect,
              changed: edited,
            ),
          ]),
          gap(14),
          PerchButton(
            locked
                ? w.commonTryAgain
                : busy
                ? w.setupConnecting
                : w.perchConnect,
            busy
                ? null
                : locked
                ? retry
                : connect,
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(14, 14, 14, 0),
            child: PerchMessage(
              problem ?? w.perchServerHint,
              wrong: problem != null,
            ),
          ),
        ],
      ),
      foot: PerchFoot([PerchLink(w.perchWhere, () => _explain(context))]),
    );
  }
}

Future<void> _explain(BuildContext context) => showReaderSheet<void>(
  context: context,
  constraints: const BoxConstraints(maxWidth: 520),
  backgroundColor: preferenceBackground(context, sheet: true),
  rounded: true,
  timing: SheetMotion.form,
  builder: (context) {
    final w = context.words;
    return SafeArea(
      top: false,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          SettingsHeading(
            w.perchWhere,
            leading: circle(
              w.commonClose,
              Icons.close_rounded,
              () => Navigator.maybePop(context),
            ),
          ),
          Flexible(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
              child: PhoneGroup([
                PhoneRow(
                  w.perchWhereInvited,
                  subtitle: w.perchWhereInvitedNote,
                ),
                PhoneRow(w.perchWhereOwner, subtitle: w.perchWhereOwnerNote),
              ]),
            ),
          ),
        ],
      ),
    );
  },
);
