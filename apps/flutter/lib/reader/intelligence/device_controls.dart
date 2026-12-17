import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/personal.dart';
import '../../kit.dart';
import '../components.dart';
import 'device_controller.dart';
import 'device_models.dart';
import 'device_status.dart';
import 'sign_in.dart';

class DeviceControls extends StatefulWidget {
  const DeviceControls(
    this.controller, {
    this.reviewOnly = false,
    this.sample,
    super.key,
  });
  final DeviceController controller;
  final bool reviewOnly;
  final Widget Function(DeviceAccount)? sample;
  @override
  State<DeviceControls> createState() => _DeviceControlsState();
}

class _DeviceControlsState extends State<DeviceControls> {
  DeviceController get c => widget.controller;
  DeviceAccount? welcomed;
  @override
  void initState() {
    super.initState();
    c.addListener(checkWelcome);
    c.run(PersonalAction.status);
  }

  @override
  void dispose() {
    c.removeListener(checkWelcome);
    c.dispose();
    super.dispose();
  }

  void checkWelcome() {
    final reply = c.value;
    if (widget.reviewOnly ||
        reply == null ||
        identical(welcomed, reply) ||
        reply.state != 'PLAN' ||
        reply.notice != 'FIRST_PLAN') {
      return;
    }
    welcomed = reply;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted ||
          ModalRoute.of(context)?.isCurrent != true ||
          c.value != reply) {
        return;
      }
      showPanel<void>(
        context,
        Builder(
          builder: (parent) => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              text(context.words.settingsChatgptConnected, 20, bold: true),
              gap(16),
              text(
                c.accounts.sampleOnly
                    ? context.words.settingsChatgptSampleNote
                    : context.words.settingsChatgptConnectedNote,
                15,
                color: muted,
                height: 1.45,
              ),
              gap(20),
              FilledButton(
                onPressed: () => Navigator.of(parent).pop(),
                child: Text(context.words.settingsGotIt),
              ),
            ],
          ),
        ),
      );
    });
  }

  Future<void> switchAccount() async {
    final slots = c.slots();
    final index = await showPanel<int>(
      context,
      Builder(
        builder: (ctx) => FutureBuilder(
          future: slots,
          builder: (_, snapshot) {
            final values = snapshot.data;
            return Semantics(
              container: true,
              explicitChildNodes: true,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (int i = 0; i < 3; i++)
                    ListTile(
                      title: Text('Account ${i + 1}'),
                      selected: i == c.slot,
                      subtitle: Text(
                        values == null
                            ? context.words.optionsChecking
                            : [
                                summarize([values[i]]).label,
                                ?values[i].preferred,
                              ].join(' · '),
                      ),
                      trailing: i == c.slot ? const WpGlyph(Icons.check) : null,
                      onTap: values == null
                          ? null
                          : () => Navigator.pop(ctx, i),
                    ),
                  Text(context.words.optionsAccountOwnSignIn),
                ],
              ),
            );
          },
        ),
      ),
    );
    if (mounted && index != null) c.chooseSlot(index);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: c,
    builder: (context, _) {
      final reply = c.value;
      final busy = c.busy != null;
      if (c.accounts.sampleOnly &&
          widget.sample != null &&
          !busy &&
          reply != null &&
          reply.sample != 'NONE' &&
          (reply.state == 'PLAN' || reply.state == 'SIGNED_OUT')) {
        return widget.sample!(reply);
      }
      return Semantics(
        container: true,
        explicitChildNodes: true,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (!widget.reviewOnly && c.chat && !c.accounts.sampleOnly)
              Semantics(
                container: true,
                child: ListTile(
                  title: Text(
                    'Account ${c.slot + 1}${busy ? "" : " · Switch or add"}',
                  ),
                  trailing: const Icon(Icons.unfold_more),
                  onTap: busy ? null : switchAccount,
                ),
              ),
            Semantics(
              liveRegion: true,
              container: true,
              child: text(
                widget.reviewOnly &&
                        !busy &&
                        reply?.state == 'SIGNED_OUT' &&
                        reply?.notice == 'NONE'
                    ? context.words.optionsStatusNoConnection
                    : deviceStatus(c),
                16,
                height: 1.4,
              ),
            ),
            gap(14),
            if (reply != null &&
                reply.state == 'PLAN' &&
                !widget.reviewOnly &&
                c.chat &&
                !c.accounts.sampleOnly &&
                (!busy || c.busy!.model))
              DeviceModels(c, reply),
            if (c.busy == PersonalAction.connect)
              OutlinedButton(
                onPressed: c.cancelling ? null : c.cancel,
                child: Text(context.words.commonCancel),
              )
            else if (reply == null || busy && !c.busy!.model)
              const LinearProgressIndicator()
            else if (reply.state == 'UNKNOWN' ||
                reply.notice == 'BUSY' ||
                widget.reviewOnly &&
                    !reply.removable &&
                    reply.notice == 'FAILED' ||
                reply.notice == 'UNAVAILABLE')
              FilledButton(
                onPressed: () => c.run(PersonalAction.status),
                child: Text(context.words.optionsCheckAgain),
              )
            else if (!reply.removable &&
                const {
                  'CHECK_CHATGPT',
                  'CHECK_KEYS',
                  'LOCAL_ONLY',
                }.contains(reply.notice)) ...[
              if (c.chat)
                TextButton(
                  onPressed: () => openProvider(
                    context,
                    Uri.parse(
                      'https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites',
                    ),
                  ),
                  child: Text(context.words.optionsHowToDisconnect),
                )
              else
                management(),
              Text(
                c.chat
                    ? context.words.optionsDismissChatgptNote
                    : context.words.optionsDismissOpenrouterNote,
              ),
              OutlinedButton(
                onPressed: () => c.run(PersonalAction.acknowledge),
                child: Text(context.words.optionsDismissWarning),
              ),
            ] else if (reply.removable) ...[
              OutlinedButton(
                onPressed: busy
                    ? null
                    : () => c.run(
                        c.chat ? PersonalAction.revoke : PersonalAction.remove,
                      ),
                child: Text(
                  c.chat
                      ? context.words.optionsSignOutRevoke
                      : context.words.optionsRemoveFromDevice,
                ),
              ),
              if (!c.chat) Text(context.words.optionsRemovingLeavesKey),
              if (!busy && !widget.reviewOnly) management(),
            ] else if (!widget.reviewOnly) ...[
              text(context.words.optionsConnectEligible, 14, color: muted),
              gap(12),
              FilledButton(
                onPressed: () => c.run(PersonalAction.connect),
                child: Text(
                  c.chat
                      ? context.words.optionsContinueChatgpt
                      : context.words.optionsConnectOpenrouter,
                ),
              ),
            ],
          ],
        ),
      );
    },
  );
  Widget management() => TextButton(
    onPressed: () => openProvider(
      context,
      Uri.parse(
        c.chat
            ? 'https://chatgpt.com/settings/usage'
            : 'https://openrouter.ai/settings/keys',
      ),
    ),
    child: Text(
      c.chat
          ? context.words.optionsManageUsage
          : context.words.optionsManageKeys,
    ),
  );
}
