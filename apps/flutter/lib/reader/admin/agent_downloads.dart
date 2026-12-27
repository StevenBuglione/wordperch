import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../ui/readable_text.dart';
import '../i18n/language.dart';
import 'common.dart';

final _pem = RegExp(
  r'-----BEGIN PUBLIC KEY-----[\s\S]*?-----END PUBLIC KEY-----',
);

List<String> publicKeys(String pasted) => [
  for (final key in _pem.allMatches(pasted)) '${key[0]!}\n',
];

Future<void> openTerms(BuildContext context, String address) async {
  final opened = await launchUrl(
    Uri.parse(address),
    mode: LaunchMode.externalApplication,
  );
  if (!opened && context.mounted) toast(context, address);
}

class ProgramTerms extends StatelessWidget {
  const ProgramTerms(this.address, {super.key});
  final String address;

  @override
  Widget build(BuildContext context) => TextButton(
    onPressed: () => openTerms(context, address),
    child: Text(context.words.adminAgentReadTerms),
  );
}

class AgentRegistry extends StatelessWidget {
  const AgentRegistry(this.registry, this.page, {super.key});
  final Json? registry;
  final OwnerSectionState page;

  Future<void> send(Operation operation, {Json? body}) async {
    String? refusal;
    await page.change(() async {
      final reply = await page.api.call(
        operation,
        body: body,
        allow: const {422},
      );
      if (reply.status == 422) refusal = reply.object['message'] as String?;
    });
    if (refusal case final message? when page.mounted) {
      toast(page.context, message);
    }
  }

  Future<void> choose(BuildContext context) async {
    final w = context.words;
    final entered =
        await ownerForm(context, (w) => w.adminAgentRegistryChoose, [
          OwnerField(
            'address',
            (w) => w.adminSpeechAddress,
            value: registry?['address'] as String? ?? '',
            hint: (w) => w.adminAgentRegistryAddressHint,
          ),
          OwnerField(
            'keys',
            (w) => w.clientPublicSigningKey,
            multiline: true,
            hint: (w) => w.adminAgentRegistryKeysHint,
          ),
        ]);
    if (entered == null || !page.mounted) return;
    final keys = publicKeys(entered['keys'] ?? '');
    if (keys.isEmpty) {
      toast(page.context, w.adminAgentRegistryKeysHint);
      return;
    }
    await send(
      Operation.adminSetAgentRecipeRegistry,
      body: {'address': entered['address']!.trim(), 'publicKeys': keys},
    );
  }

  Future<void> forget(BuildContext context) async {
    if (await confirm(
      context,
      (w) => w.adminAgentRegistryForget,
      (w) => w.adminAgentRegistryForgetHelp,
      (w) => w.commonRemove,
      destructive: true,
    )) {
      await send(Operation.adminForgetAgentRecipeRegistry);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        section(w.adminAgentRegistry, w.adminAgentRegistryHelp),
        panel([
          if (registry case final registry?) ...[
            ReadableText(registry['address'] as String),
            ReadableText(listText(registry['keyIds'])),
          ] else
            Text(w.adminAgentRegistryNone),
          actions([
            TextButton(
              onPressed: () => choose(context),
              child: Text(
                registry == null
                    ? w.adminAgentRegistryChoose
                    : w.adminSpeechChange,
              ),
            ),
            if (registry != null)
              TextButton(
                style: destructiveStyle(context),
                onPressed: () => forget(context),
                child: Text(w.commonRemove),
              ),
          ]),
        ]),
      ],
    );
  }
}
