import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../i18n/language.dart';
import 'common.dart';
import 'provider_review.dart';

final _pem = RegExp(
  r'-----BEGIN PUBLIC KEY-----[\s\S]*?-----END PUBLIC KEY-----',
);

List<String> publicKeys(String pasted) => [
  for (final key in _pem.allMatches(pasted)) '${key[0]!}\n',
];

class ProgramTerms extends StatelessWidget {
  const ProgramTerms(this.address, {super.key});
  final String address;

  @override
  Widget build(BuildContext context) => TextButton(
    onPressed: () async {
      final opened = await launchUrl(
        Uri.parse(address),
        mode: LaunchMode.externalApplication,
      );
      if (!opened && context.mounted) toast(context, address);
    },
    child: Text(context.words.adminAgentReadTerms),
  );
}

class AgentDownloads extends StatelessWidget {
  const AgentDownloads(this.recipes, this.page, {super.key});
  final Json recipes;
  final OwnerSectionState page;

  Future<void> send(Operation operation, {Json? body, String? program}) async {
    String? refusal;
    await page.change(() async {
      final reply = await page.api.call(
        operation,
        path: {'program': ?program},
        body: body,
        allow: const {422},
      );
      if (reply.status == 422) refusal = reply.object['message'] as String?;
    });
    if (refusal case final message? when page.mounted) {
      toast(page.context, message);
    }
  }

  Future<void> decide(BuildContext context, Json program) async {
    final w = context.words;
    final name = program['name'] as String;
    final vendor = program['vendor'] as String;
    final approved = program['approved'] == true;
    final sure = approved
        ? await confirm(
            context,
            w.adminAgentStopTitle(name),
            w.adminAgentStopHelp,
            w.adminAgentStop,
            destructive: true,
          )
        : await reviewProvider(context, w.adminAgentAllowTitle(name), [
            w.adminAgentAllowTerms(vendor, program['terms'] as String),
            if (program['reviewed'] != true) w.adminAgentNotReviewed(vendor),
            w.adminAgentAllowSources(listText(program['sources'])),
          ], w.adminAgentAllowConfirm);
    if (!sure || !page.mounted) return;
    await send(
      Operation.adminApproveAgentDownload,
      program: program['id'] as String,
      body: {'approved': !approved, 'terms': program['terms']},
    );
  }

  Future<void> choose(BuildContext context) async {
    final w = context.words;
    final entered = await ownerForm(context, w.adminAgentRegistryChoose, [
      OwnerField(
        'address',
        w.adminSpeechAddress,
        value: (recipes['registry'] as Json?)?['address'] as String? ?? '',
        hint: w.adminAgentRegistryAddressHint,
      ),
      OwnerField(
        'keys',
        w.clientPublicSigningKey,
        multiline: true,
        hint: w.adminAgentRegistryKeysHint,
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

  Widget program(BuildContext context, Json one) {
    final w = context.words;
    final approved = one['approved'] == true;
    return panel([
      text('${one['name']} · ${one['version']}', 17, bold: true),
      Text(switch (one['origin']) {
        'bundled' => w.adminAgentBundled,
        'wordperch' => w.adminAgentSigned,
        'owner' => w.adminAgentOwnKey,
        _ => w.adminAgentFromPlugin,
      }),
      if (one['reviewed'] != true)
        Text(w.adminAgentNotReviewed(one['vendor'] as String)),
      if (one['unavailable'] case final String why) Text(why),
      if (one['problem'] case final String why) Text(why),
      Text(
        approved
            ? w.adminAgentAllowed(dateAt(context, one['approvedAt'] as int?))
            : w.adminAgentWaiting,
      ),
      actions([
        TextButton(
          style: approved ? destructiveStyle(context) : null,
          onPressed: one['unavailable'] != null && !approved
              ? null
              : () => decide(context, one),
          child: Text(approved ? w.adminAgentStop : w.adminAgentAllow),
        ),
        ProgramTerms(one['terms'] as String),
      ]),
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final registry = recipes['registry'] as Json?;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        section(w.adminAgentDownloads, w.adminAgentDownloadsHelp),
        for (final one in items(recipes, 'programs')) program(context, one),
        section(w.adminAgentRegistry, w.adminAgentRegistryHelp),
        panel([
          if (registry == null)
            Text(w.adminAgentRegistryNone)
          else ...[
            SelectableText(registry['address'] as String),
            SelectableText(listText(registry['keyIds'])),
          ],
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
                onPressed: () async {
                  if (await confirm(
                    context,
                    w.adminAgentRegistryForget,
                    w.adminAgentRegistryForgetHelp,
                    w.commonRemove,
                    destructive: true,
                  )) {
                    await send(Operation.adminForgetAgentRecipeRegistry);
                  }
                },
                child: Text(w.commonRemove),
              ),
          ]),
        ]),
      ],
    );
  }
}
