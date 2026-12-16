import 'package:flutter/material.dart';
import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'components.dart';
import 'owner_page.dart';

class AccessPage extends StatefulWidget {
  const AccessPage(
    this.access,
    this.entry,
    this.open, {
    super.key,
    this.navigate,
    this.invitation,
    this.changeServer,
  });
  final VoidCallback? changeServer;
  final Access access;
  final Entrance entry;
  final String? invitation;
  final ValueChanged<ReaderIdentity> open;
  final ValueChanged<Uri>? navigate;
  @override
  State<AccessPage> createState() => _AccessPage();
}

class _AccessPage extends State<AccessPage> {
  late var entry = widget.entry;
  late var form = entry.form;
  final label = TextEditingController(),
      secret = TextEditingController(),
      invitation = TextEditingController();
  bool busy = false, invite = false;
  @override
  void initState() {
    super.initState();
    if (widget.invitation != null) {
      invite = true;
      invitation.text = widget.invitation!;
      if (form == AccessForm.external) form = AccessForm.password;
    }
  }

  String? problem;
  bool get signingIn => [AccessForm.password, AccessForm.key].contains(form);
  bool get owner => [AccessForm.claim, AccessForm.recover].contains(form);
  @override
  void dispose() {
    label.dispose();
    secret.dispose();
    invitation.dispose();
    super.dispose();
  }

  void choose(AccessForm next) {
    FocusScope.of(context).unfocus();
    setState(() {
      form = next;
      label.clear();
      secret.clear();
      problem = null;
    });
  }

  Future<void> submit() async {
    if (busy) return;
    setState(() {
      busy = true;
      problem = null;
    });
    try {
      if (signingIn) {
        final reader = await Accounts(widget.access.api).signIn(
          key: form == AccessForm.key ? secret.text : '',
          username: form == AccessForm.password ? label.text : null,
          password: form == AccessForm.password ? secret.text : null,
          invitation: invite && invitation.text.trim().isNotEmpty
              ? invitation.text.trim()
              : null,
        );
        if (mounted) widget.open(reader);
        return;
      }
      if (owner) await widget.access.claim(label.text, secret.text);
      if (form == AccessForm.connect) {
        await widget.access.linkLibrary(label.text, secret.text);
      }
      final result = await widget.access.entrance();
      if (mounted) {
        entry = result;
        choose(entry.form);
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          problem = e is ApiFailure && (e.status == 401 || e.status == 400)
              ? 'Check your details and try again.'
              : humanError(e);
        });
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final title = switch (form) {
      AccessForm.claim => 'Set up your library',
      AccessForm.recover => 'Owner sign-in',
      AccessForm.connect => 'Connect Kavita',
      AccessForm.wait => 'Waiting for your library',
      _ => 'Welcome back',
    };
    final provider = entry.oidc;
    final waiting = form == AccessForm.wait;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(24),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 390),
          child: AutofillGroup(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                text(title, 38, book: true, align: TextAlign.center),
                gap(10),
                text(
                  waiting
                      ? 'Finish setting up the server in a browser.'
                      : signingIn || form == AccessForm.external
                      ? 'Sign in to your reading account.'
                      : owner
                      ? 'Use the code from your server.'
                      : 'Use the address and authentication key from your library.',
                  16,
                  color: muted,
                  align: TextAlign.center,
                ),
                gap(34),
                if (!waiting && form != AccessForm.external) ...[
                  if (form != AccessForm.key) ...[
                    TextField(
                      controller: label,
                      enabled: !busy,
                      textInputAction: TextInputAction.next,
                      autocorrect: false,
                      keyboardType: form == AccessForm.connect
                          ? TextInputType.url
                          : TextInputType.text,
                      autofillHints: signingIn
                          ? const [AutofillHints.username]
                          : null,
                      decoration: InputDecoration(
                        labelText: owner
                            ? 'Owner name'
                            : form == AccessForm.connect
                            ? 'Kavita address'
                            : 'Username',
                      ),
                    ),
                    gap(14),
                  ],
                  TextField(
                    controller: secret,
                    enabled: !busy,
                    autocorrect: false,
                    enableSuggestions: false,
                    obscureText: true,
                    autofillHints: form == AccessForm.password
                        ? const [AutofillHints.password]
                        : null,
                    onSubmitted: (_) => submit(),
                    decoration: InputDecoration(
                      labelText: owner
                          ? 'Server code'
                          : form == AccessForm.password
                          ? 'Password'
                          : form == AccessForm.connect
                          ? 'Authentication key'
                          : 'Kavita API key',
                    ),
                  ),
                  if (signingIn && invite) ...[
                    gap(14),
                    TextField(
                      controller: invitation,
                      enabled: !busy,
                      autocorrect: false,
                      decoration: const InputDecoration(
                        labelText: 'Invitation code',
                      ),
                      onSubmitted: (_) => submit(),
                    ),
                  ],
                  gap(20),
                ],
                if (problem != null) ...[
                  Semantics(
                    liveRegion: true,
                    child: text(problem!, 15, color: gold),
                  ),
                  gap(14),
                ],
                if (busy)
                  const Center(child: CircularProgressIndicator.adaptive())
                else ...[
                  if (form != AccessForm.external)
                    action(
                      signingIn
                          ? 'Sign in'
                          : waiting
                          ? 'Check again'
                          : 'Continue',
                      null,
                      submit,
                      primary: true,
                    ),
                  if (signingIn || form == AccessForm.external) ...[
                    if (provider != null && widget.navigate != null) ...[
                      gap(12),
                      action(
                        'Continue with $provider',
                        null,
                        () => widget.navigate!(widget.access.provider),
                      ),
                    ],
                    if (entry.kavita)
                      TextButton(
                        onPressed: () => choose(
                          form == AccessForm.password
                              ? AccessForm.key
                              : AccessForm.password,
                        ),
                        child: Text(
                          form == AccessForm.password
                              ? 'Use a Kavita API key'
                              : 'Use a password',
                        ),
                      ),
                    if (!invite)
                      TextButton(
                        onPressed: () => setState(() {
                          invite = true;
                          if (form == AccessForm.external) {
                            form = AccessForm.password;
                          }
                        }),
                        child: const Text('I have an invitation'),
                      ),
                    if (widget.changeServer != null)
                      TextButton(
                        onPressed: widget.changeServer,
                        child: const Text('Change server'),
                      ),
                    if (widget.access.browser)
                      TextButton(
                        onPressed: () => entry.admin
                            ? showPage<void>(context, OwnerPage(widget.access))
                            : choose(AccessForm.recover),
                        child: Text(
                          entry.admin ? 'Administration' : 'Owner sign-in',
                        ),
                      ),
                  ],
                  if (form == AccessForm.recover && entry.form != form)
                    TextButton(
                      onPressed: () => choose(entry.form),
                      child: const Text('Back to sign in'),
                    ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
