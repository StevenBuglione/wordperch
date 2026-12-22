import 'package:material_ui/material_ui.dart';

import '../../data/picker.dart'
    if (dart.library.js_interop) '../../data/web_picker.dart';
import '../i18n/language.dart';
import 'common.dart';
import 'disclosures.dart';
import 'metadata.dart';
import 'provider_review.dart';
import 'runtime.dart';
import 'speech_service.dart';
import 'voice_service.dart';

class OwnerIntelligence extends StatelessWidget {
  const OwnerIntelligence(this.api, {super.key});
  final Api api;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      OwnerSection(api, Operation.adminSettings, (c, value, page) {
        final operator = value['codexOperator'] == true;
        void update(Json input) =>
            page.send(Operation.updateAdminSettings, body: input);
        Widget gate(
          String label,
          String key,
          bool available,
          List<String> terms,
        ) {
          final active = value[key] == true;
          return panel([
            OwnerToggle(
              title: label,
              subtitle: !available && !active
                  ? key == 'codexVoice'
                        ? context.words.clientEnableTheOperatorPlanFirst
                        : context.words.clientUnavailableOnThisServer
                  : operator && key != 'claudeReaders'
                  ? 'Operator · ${value['codexOperatorName'] ?? "You"}'
                  : context.words.clientEachReaderSignsInSeparately,
              value: active,
              onChanged: !available && !active
                  ? null
                  : (on) async {
                      if (on &&
                          key == 'claudeReaders' &&
                          !await reviewProvider(
                            c,
                            label,
                            terms,
                            claudeConfirm,
                          )) {
                        return;
                      }
                      if (c.mounted) update({key: on});
                    },
            ),
            for (final t in terms)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Text(t, style: const TextStyle(color: muted)),
              ),
          ]);
        }

        final open = value['readerOpenCode'] as Json?;
        final fixed = open?['fixed'] == true;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (open != null)
              panel([
                OwnerToggle(
                  title: context.words.adminOpencodeSwitch,
                  subtitle: displayOf(c).readerChrome ? null : openNote,
                  value: open['on'] == true,
                  onChanged: fixed
                      ? null
                      : (on) => update({
                          'readerOpenCode': {'on': on},
                        }),
                ),
                if (displayOf(c).readerChrome)
                  text(openNote, 16, color: muted, tracking: -.24),
                const Text(freeTrade),
                gap(14),
                SelectableText('Free model · ${open['freeModel'] ?? "—"}'),
                if (fixed)
                  Text(context.words.adminOpencodeFixed)
                else
                  actions([
                    TextButton(
                      onPressed: () async {
                        final input = await ownerForm(
                          c,
                          context.words.settingsFreeModel,
                          [
                            OwnerField(
                              'freeModel',
                              context.words.clientOpenRouterModelID,
                              value: open['freeModel'] as String? ?? '',
                              hint: 'Use the exact name ending in :free.',
                            ),
                          ],
                        );
                        if (c.mounted && input != null) {
                          update({'readerOpenCode': input});
                        }
                      },
                      child: Text(context.words.clientChangeFreeModel),
                    ),
                    TextButton(
                      onPressed: openFreeModels,
                      child: Text(context.words.adminFindFreeModels),
                    ),
                  ]),
              ]),
            ContainerStatus(api),
            section(context.words.adminClaudeReaders),
            gate(
              'Allow readers to connect their own Claude plan',
              'claudeReaders',
              value['claudeOffered'] == true,
              claudeTerms,
            ),
            section(context.words.adminCodexOperator),
            gate(
              'Allow the operator’s ChatGPT plan through Codex',
              'codexOperator',
              value['codexOffered'] == true,
              codexTerms,
            ),
            gate(
              'Allow the operator’s ChatGPT voice through Codex',
              'codexVoice',
              operator,
              voiceTerms,
            ),
          ],
        );
      }),
      SpeechServicePanel(api),
      VoiceServicePanel(api),
      MetadataJobs(api),
    ],
  );
}
