import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../approval/provider_mark.dart';
import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../app/tool_page.dart';
import '../../books.dart' show passage;
import 'profile.dart';

const accountPages = {
  Destination.accounts,
  Destination.connect,
  Destination.revoke,
  Destination.approval,
  Destination.authCode,
  Destination.expired,
  Destination.budget,
};

class Connections extends StatelessWidget {
  const Connections(this.d, this.page, {super.key});
  final Display d;
  final Destination page;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final service = p.connector;
    final linked = p.state(service) == LinkState.linked;
    final pending = p.state(service) == LinkState.removalPending;
    final confirmed = p.on('Approved');
    void done() {
      if (c.nav
          .stack(c.nav.active)
          .any((v) => v.target == Destination.accounts)) {
        c.nav.returnTo(Destination.accounts);
      } else {
        c.nav.go(Destination.accounts);
      }
    }

    return switch (page) {
      Destination.accounts => ToolPage(
        d,
        'Intelligence',
        'Your AI accounts',
        'Connection examples only. Model and task availability depend on the account.',
        icon: Icons.power_outlined,
        controls: [
          for (final item in Connector.values) _ConnectorRow(d, item),
          c.link(Destination.budget, null, Icons.history),
          c.link(
            Destination.models,
            'Default and book preferences',
            Icons.settings_outlined,
          ),
          c.link(
            Destination.approval,
            'Review the request on your phone',
            Icons.smartphone,
          ),
        ],
      ),
      Destination.connect => ToolPage(
        d,
        'AI accounts',
        service.label,
        'Preview only. No sign-in page opens and no credentials are collected.',
        icon: Icons.lock_outline,
        controls: [
          c.heading('How it would connect'),
          c.note(service.method),
          c.note(
            service == Connector.openRouter
                ? 'Check the spending limit and provider access before using a key.'
                : 'Your provider handles sign-in. Signing in alone never shares a book.',
          ),
          c.heading('Review access'),
          c.note(
            'Use for this reader only. Each request shows the selected material. Sign out here to stop access.',
          ),
          if (service == Connector.copilot)
            c.link(Destination.authCode, null, Icons.smartphone)
          else
            c.button('Preview connection', () {
              p.connect();
              done();
            }, Icons.shield_outlined),
          c.cancel(),
        ],
      ),
      Destination.revoke => ToolPage(
        d,
        'AI accounts',
        service.label,
        'Your saved notes and books stay with you.',
        icon: Icons.shield_outlined,
        controls: [
          if (!pending) ...[
            c.note(
              'Stop using this account in WordPerch and request removal at the provider.',
            ),
            c.button('Disconnect', p.disconnect, Icons.close),
            c.cancel(),
          ] else ...[
            c.heading('Provider confirmation pending'),
            c.note(
              'Access is turned off here. We couldn’t confirm removal with the provider.',
            ),
            c.button('Retry in preview', () {
              p.confirmRemoval();
              done();
            }, Icons.refresh),
          ],
        ],
      ),
      Destination.authCode => ToolPage(
        d,
        'AI accounts',
        linked ? 'Connected' : 'Continue with ${service.label}',
        linked
            ? 'Only this fictional session is linked.'
            : 'Match the code on your own device before approving.',
        icon: Icons.smartphone,
        controls: [
          if (!linked) ...[
            c.quote('Sample code', 'MAP  742'),
            c.button('Simulate approval', p.connect, Icons.shield_outlined),
            c.link(Destination.expired, 'Try an expired code'),
            c.cancel(),
          ] else
            c.button('Done', done),
        ],
      ),
      Destination.expired => ToolPage(
        d,
        'Sign-in',
        'That code expired',
        'Nothing was connected. Request a fresh code to try again.',
        icon: Icons.hourglass_empty,
        controls: [
          ToolRow(d, 'Get another code', () {
            if (!c.nav.returnTo(Destination.authCode)) {
              c.nav.go(Destination.authCode);
            }
          }, icon: Icons.refresh),
          ToolRow(d, 'AI accounts', done, icon: Icons.chevron_left),
        ],
      ),
      Destination.approval => ToolPage(
        d,
        'One request',
        confirmed ? 'Approved in preview' : 'Allow this once?',
        'Living Room TV   ·   ${service.label}   ·   Sample only',
        icon: Icons.shield_outlined,
        controls: [
          c.quote('Chapter 7 · Selected text', passage),
          c.note(
            'One explanation. No personal notes or other chapters included.',
          ),
          if (!confirmed) ...[
            c.button('Allow once', () => p.toggle('Approved')),
            action('Decline', Icons.close, c.nav.back, tv: d.couch),
          ] else
            c.button('Done', () {
              p.toggle('Approved');
              c.nav.back();
            }),
        ],
      ),
      Destination.budget => ToolPage(
        d,
        'Intelligence',
        'Plan & limits',
        'Example activity for this profile only.',
        icon: Icons.auto_awesome_outlined,
        controls: [
          c.quote(service.label, '3 of 10 requests used'),
          c.meter(.3),
          c.toggle('Ask before paid requests'),
          c.toggle('Warn near my limit'),
          c.link(Destination.receipt, 'Last explanation', Icons.history),
          c.link(Destination.accounts, 'Manage accounts', Icons.power_outlined),
        ],
      ),
      _ => throw StateError('Unknown connection step'),
    };
  }
}

class _ConnectorRow extends StatelessWidget {
  const _ConnectorRow(this.d, this.item);
  final Display d;
  final Connector item;
  @override
  Widget build(BuildContext context) {
    final p = context.watch<Profile>();
    final nav = context.read<AppNavigation>();
    final state = p.state(item);
    return ToolRow(
      d,
      item.label,
      () {
        p.choose('provider', item.index);
        nav.go(
          state == LinkState.disconnected
              ? Destination.connect
              : Destination.revoke,
        );
      },
      first: item.index == 0,
      leading:
          (switch (item) {
            Connector.chatGPT => ProviderMark.openai,
            Connector.claude => ProviderMark.claude,
            Connector.antigravity => ProviderMark.antigravity,
            Connector.openRouter => ProviderMark.openrouter,
            Connector.copilot => null,
          })?.glyph(
            d.couch
                ? 32
                : d.split
                ? 23
                : 21,
          ),
      icon: Icons.power_outlined,
      subtitle: switch (state) {
        LinkState.linked => 'Connected in preview',
        LinkState.removalPending => 'Removal pending',
        LinkState.disconnected => d.couch ? 'Continue on phone' : item.method,
      },
    );
  }
}
