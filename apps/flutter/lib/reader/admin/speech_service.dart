import 'package:material_ui/material_ui.dart';

import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import 'common.dart';

String speechRefusal(ReaderStrings w, ApiFailure failure) =>
    switch (failure.code) {
      'speech_address_refused' ||
      'invalid_speech_service' => w.adminSpeechRefused,
      'speech_key_rejected' => w.adminSpeechKeyRejected,
      'speech_key_needed' => w.adminSpeechKeyNeeded,
      'speech_voices_needed' => w.adminSpeechVoicesNeeded,
      'speech_unavailable' || 'speech_failed' => w.adminSpeechUnavailable,
      _ => humanError(failure),
    };

class SpeechServicePanel extends StatelessWidget {
  const SpeechServicePanel(this.api, {super.key});
  final Api api;

  Future<void> edit(
    BuildContext context,
    Json service,
    OwnerSectionState page,
  ) async {
    final w = context.words;
    final address = service['address'] as String? ?? '';
    final entered = await ownerForm(context, (w) => w.adminSpeechConnect, [
      OwnerField(
        'address',
        (w) => w.adminSpeechAddress,
        value: address,
        hint: (w) => w.adminSpeechAddressHint,
      ),
      OwnerField(
        'key',
        (w) => w.adminSpeechKey,
        secret: true,
        optional: true,
        hint: (w) => service['hasKey'] == true
            ? w.adminSpeechKeySaved
            : w.adminSpeechKeyHint,
      ),
      OwnerField(
        'model',
        (w) => w.adminSpeechModel,
        value: service['model'] as String? ?? '',
        optional: true,
        hint: (w) => w.adminSpeechModelHint,
      ),
      OwnerField(
        'voices',
        (w) => w.adminSpeechVoices,
        value: listText(service['voices']),
        optional: true,
        hint: (w) => w.adminSpeechVoicesHint,
      ),
      OwnerField(
        'certificate',
        (w) => w.adminSpeechCertificate,
        optional: true,
        multiline: true,
        hint: (w) => service['hasCertificate'] == true
            ? w.adminSpeechCertificateSaved
            : w.adminSpeechCertificateHint,
      ),
    ]);
    if (entered == null || !page.mounted) return;
    String? refusal;
    await page.change(() async {
      try {
        await api.call(
          Operation.setAdminSpeech,
          body: {
            'address': entered['address'],
            'model': entered['model'],
            'voices': splitWords(entered['voices'] ?? ''),
            for (final secret in ['key', 'certificate'])
              if (entered[secret]?.isNotEmpty == true) secret: entered[secret],
          },
          requestTimeout: const Duration(seconds: 60),
        );
      } on ApiFailure catch (failure) {
        refusal = speechRefusal(w, failure);
      }
    });
    if (refusal case final message? when page.mounted) {
      toast(page.context, message);
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      section(context.words.adminSpeechTitle, context.words.adminSpeechHelp),
      OwnerSection(api, Operation.getAdminSpeech, (c, service, page) {
        final w = c.words;
        final address = service['address'] as String? ?? '';
        final model = service['model'] as String? ?? '';
        final connected = address.isNotEmpty;
        return panel([
          if (connected) ...[
            ReadableText(address),
            if (model.isNotEmpty) Text('${w.adminSpeechModel} · $model'),
          ] else
            Text(w.adminSpeechNone),
          actions([
            TextButton(
              onPressed: () => edit(c, service, page),
              child: Text(
                connected ? w.adminSpeechChange : w.adminSpeechConnect,
              ),
            ),
            if (connected)
              TextButton(
                style: destructiveStyle(c),
                onPressed: () async {
                  if (await confirm(
                    c,
                    (w) => w.adminSpeechRemove,
                    (w) => w.adminSpeechRemoveHelp,
                    (w) => w.commonRemove,
                    destructive: true,
                  )) {
                    await page.send(Operation.deleteAdminSpeech);
                  }
                },
                child: Text(w.commonRemove),
              ),
          ]),
        ]);
      }),
    ],
  );
}
