import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart';
import '../i18n/language.dart';
import '../intelligence/account_question.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'provider_review.dart';

String? ownerVoiceRefusal(ReaderStrings w, String code) => switch (code) {
  'voice_owner_only' => w.adminOwnerVoiceTaken,
  'voice_reader_required' => w.adminOwnerVoiceReader,
  'voice_agreement_changed' => w.adminOwnerVoiceChanged,
  _ => null,
};

class OwnerVoices extends StatelessWidget {
  const OwnerVoices(this.voices, this.page, {super.key});
  final List<OwnerVoice> voices;
  final OwnerSectionState page;

  Future<void> change(
    BuildContext context,
    OwnerVoice voice, {
    required bool on,
  }) async {
    final w = context.words;
    if (on &&
        !await reviewProvider(
          context,
          w.adminOwnerVoiceTitle(voice.name_),
          voice.points,
          w.connectTermsAgree,
        )) {
      return;
    }
    if (!page.mounted) return;
    var changed = false;
    await page.change(() async {
      try {
        await page.api.call(
          Operation.setAdminOwnerVoice,
          path: {'agent': voice.id},
          body: OwnerVoiceChange(
            on: on,
            agreed: on ? voice.version : null,
          ).toJson(),
        );
        changed = true;
      } on ApiFailure catch (failure) {
        final words = ownerVoiceRefusal(w, failure.code);
        if (words == null) rethrow;
        if (context.mounted) toast(context, words);
      }
    });
    if (on && changed && context.mounted) {
      await finishVoiceAccount(context, page.api, voice.id);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final phone = displayOf(context).readerChrome;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final voice in voices)
          _row(
            phone,
            w.adminOwnerVoice(voice.name_),
            voice,
            voice.on && !voice.yours
                ? w.adminOwnerVoiceOther
                : w.adminOwnerVoiceYours,
            (on) => unawaited(change(context, voice, on: on)),
          ),
      ],
    );
  }

  Widget _row(
    bool phone,
    String title,
    OwnerVoice voice,
    String detail,
    ValueChanged<bool> change,
  ) => phone
      ? PhoneGroup([
          PhoneToggle(title, voice.on, change, subtitle: detail),
        ], footer: voice.reason)
      : panel([
          OwnerToggle(
            title: title,
            subtitle: detail,
            value: voice.on,
            onChanged: change,
          ),
          text(voice.reason, 15, color: muted),
        ]);
}
