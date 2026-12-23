import 'package:material_ui/material_ui.dart';

import '../../data/setup.dart';
import '../../domain/setup_plan.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'connect_ai.dart';
import 'problem.dart';
import 'step_page.dart';

class AiStep extends StatelessWidget {
  const AiStep(
    this.session, {
    required this.next,
    required this.later,
    required this.back,
    required this.signIn,
    super.key,
  });
  final SetupSession session;
  final VoidCallback next, later, back, signIn;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final reader = session.reader;
    final failure = session.failure;
    final connected = session.plan.of(SetupPart.ai) == PartState.done;
    return SetupStepPage(
      title: w.setupPhoneAi,
      about: connected ? w.setupPhoneAiReady : w.setupPhoneAiAbout,
      back: back,
      busy: session.busy,
      problem: failure == null ? null : setupProblem(w, failure),
      primary: w.setupContinue,
      onPrimary: next,
      secondary: w.setupPhoneLater,
      onSecondary: later,
      children: [
        PhoneGroup([
          if (reader == null)
            PhoneRow(
              w.setupSignInToRead,
              leading: const PreferenceIcon('readers', Icons.person_outline),
              onTap: signIn,
            )
          else
            PhoneRow(
              connected ? w.setupPhoneAiManage : w.setupPhoneAiChoose,
              leading: const PreferenceIcon('intelligence', Icons.auto_awesome),
              onTap: session.busy
                  ? null
                  : () async {
                      await connectAi(context, session.access, reader);
                      await session.refresh();
                    },
            ),
        ], footer: w.setupPhoneAiNote),
      ],
    );
  }
}
