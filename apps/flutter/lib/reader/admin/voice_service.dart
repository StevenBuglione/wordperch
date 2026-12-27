import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart';
import '../../domain/marketplace.dart' show PluginNeedFacts;
import '../../ui/readable_text.dart';
import '../../ui/whole_label.dart';
import '../i18n/language.dart';
import '../market/part.dart';
import '../settings/phone_choice.dart';
import '../settings/phone_rows.dart' show PhoneType;
import 'common.dart';
import 'owner_voices.dart';

String voiceRefusal(ReaderStrings w, ApiFailure failure) =>
    switch (failure.code) {
      'voice_address_refused' || 'invalid_voice_service' => w.adminVoiceRefused,
      'voice_key_rejected' => w.adminSpeechKeyRejected,
      'voice_plugin_needed' => w.adminVoicePlugin,
      'voice_key_needed' => w.adminSpeechKeyNeeded,
      'voice_out_of_credit' => w.adminVoiceCredit,
      'voice_unavailable' || 'voice_failed' => w.adminSpeechUnavailable,
      _ => humanError(failure),
    };

class VoiceServicePanel extends StatefulWidget {
  const VoiceServicePanel(this.api, {this.titled = true, super.key});
  final Api api;
  final bool titled;
  @override
  State<VoiceServicePanel> createState() => _VoiceServiceState();
}

class _VoiceServiceState extends State<VoiceServicePanel> {
  static const _patience = Duration(seconds: 60);
  Retold? said;
  Map<String, String> refused = const {};

  Future<void> ask(OwnerSectionState page, Future<Retold?> Function() work) =>
      page.change(() async {
        Retold? words;
        try {
          words = await work();
        } on ApiFailure catch (failure) {
          words = (w) => voiceRefusal(w, failure);
        }
        if (mounted) setState(() => said = words);
      });

  Future<void> bring(PluginNeed need, OwnerSectionState page) async {
    if (await addPart(context, widget.api, need)) await page.reload();
  }

  Future<void> edit(VoiceService service, OwnerSectionState page) async {
    if (!await addPart(context, widget.api, service.plugin) || !mounted) return;
    final entered = await ownerForm(context, (w) => w.adminVoiceConnect, [
      OwnerField(
        'address',
        (w) => w.adminSpeechAddress,
        value: refused['address'] ?? service.address,
        hint: (w) => w.adminVoiceAddressHint,
      ),
      OwnerField(
        'key',
        (w) => w.adminSpeechKey,
        secret: true,
        optional: true,
        hint: (w) =>
            service.hasKey ? w.adminSpeechKeySaved : w.adminSpeechKeyHint,
      ),
      OwnerField(
        'model',
        (w) => w.adminSpeechModel,
        value: refused['model'] ?? service.model,
        optional: true,
        hint: (w) => w.adminSpeechModelHint,
      ),
      OwnerField(
        'voices',
        (w) => w.adminSpeechVoices,
        value: refused['voices'] ?? service.voices.join(', '),
        optional: true,
        hint: (w) => w.adminVoiceVoicesHint,
      ),
      OwnerField(
        'certificate',
        (w) => w.adminSpeechCertificate,
        value: refused['certificate'] ?? '',
        optional: true,
        multiline: true,
        hint: (w) => service.hasCertificate
            ? w.adminSpeechCertificateSaved
            : w.adminSpeechCertificateHint,
      ),
    ]);
    if (entered == null || !page.mounted) return;
    refused = {
      for (final MapEntry(:key, :value) in entered.entries)
        if (key != 'key') key: value,
    };
    String? secret(String name) =>
        entered[name]?.isNotEmpty == true ? entered[name] : null;
    await ask(page, () async {
      await widget.api.call(
        Operation.setAdminVoice,
        body: VoiceServiceChange(
          address: entered['address'] ?? '',
          key: secret('key'),
          certificate: secret('certificate'),
          model: entered['model'],
          voices: splitWords(entered['voices'] ?? ''),
        ).toJson(),
        requestTimeout: _patience,
      );
      refused = const {};
      return null;
    });
  }

  Future<void> test(OwnerSectionState page) => ask(page, () async {
    final reply = await widget.api.call(
      Operation.testAdminVoice,
      requestTimeout: _patience,
    );
    final heard = VoiceTest.fromJson(reply.object);
    return (ReaderStrings w) {
      final seconds = w.figures((heard.millis / 1000).toStringAsFixed(1));
      return heard.spoken
          ? w.adminVoiceTested(seconds, heard.answer)
          : w.adminVoiceTestedText(seconds, heard.answer);
    };
  });

  Future<void> disconnect(BuildContext context, OwnerSectionState page) async {
    if (await confirm(
      context,
      (w) => w.adminVoiceRemove,
      (w) => w.adminVoiceRemoveHelp,
      (w) => w.commonRemove,
      destructive: true,
    )) {
      await ask(page, () async {
        await widget.api.call(Operation.deleteAdminVoice);
        return null;
      });
    }
  }

  Widget first(
    BuildContext context,
    VoiceService service,
    OwnerSectionState page,
  ) {
    final w = context.words;
    final names = {
      '': w.adminVoiceFirstAuto,
      for (final agent in service.agents) agent.id: agent.name_,
    };
    final current = service.agent ?? '';
    void choose(String id) => page.send(
      Operation.setAdminVoiceFirst,
      body: VoiceFirstAgent(agent: id.isEmpty ? null : id).toJson(),
    );
    return panel([
      if (displayOf(context).readerChrome)
        PhoneChoice(w.adminVoiceFirst, names, current, choose)
      else ...[
        text(w.adminVoiceFirst, 16, bold: true, phone: PhoneText.body),
        gap(8),
        actions([
          for (final MapEntry(key: id, value: name) in names.entries)
            ChoiceChip(
              label: FitLine(Text(name)),
              selected: id == current,
              onSelected: (_) => choose(id),
            ),
        ]),
      ],
    ]);
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (widget.titled)
        section(context.words.adminVoiceTitle, context.words.adminVoiceHelp)
      else
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 18),
          child: text(
            context.words.adminVoiceHelp,
            PhoneType.note,
            color: muted,
          ),
        ),
      OwnerSection(widget.api, Operation.getAdminVoice, (c, json, page) {
        final w = c.words;
        final service = VoiceService.fromJson(json);
        final connected = service.address.isNotEmpty;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            panel([
              if (connected) ...[
                ReadableText(service.address),
                if (service.model.isNotEmpty)
                  Text('${w.adminSpeechModel} · ${service.model}'),
                if (service.voices.isNotEmpty)
                  Text('${w.adminSpeechVoices} · ${service.voices.join(', ')}'),
                if (service.plugin case final need?) ...[
                  Text(partState(w, need)),
                  Text(
                    w.adminVoicePlugin,
                    style: const TextStyle(color: muted),
                  ),
                ] else
                  Text(
                    w.adminVoiceTestHelp,
                    style: const TextStyle(color: muted),
                  ),
              ] else
                Text(w.adminVoiceNone),
              if (said?.call(context.words) case final words?)
                Semantics(liveRegion: true, child: Text(words)),
              actions([
                TextButton(
                  onPressed: () => edit(service, page),
                  child: Text(
                    connected ? w.adminSpeechChange : w.adminVoiceConnect,
                  ),
                ),
                if (connected) ...[
                  if (service.plugin case final need?)
                    TextButton(
                      onPressed: () => bring(need, page),
                      child: Text(
                        need.off
                            ? w.marketTurnOn
                            : need.missing
                            ? w.marketInstall
                            : w.partOpen,
                      ),
                    )
                  else
                    TextButton(
                      onPressed: () => test(page),
                      child: Text(w.adminVoiceTest),
                    ),
                  TextButton(
                    style: destructiveStyle(c),
                    onPressed: () => disconnect(c, page),
                    child: Text(w.commonRemove),
                  ),
                ],
              ]),
            ]),
            if (service.agents.length > 1) first(c, service, page),
            if (service.ownerVoices case final voices? when voices.isNotEmpty)
              OwnerVoices(voices, page),
          ],
        );
      }),
    ],
  );
}
