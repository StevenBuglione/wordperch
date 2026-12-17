import '../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'provider_mark.dart';

/// Standalone confirmation shared by the disposable preview and local passage
/// review. It has no transport. Only the host can submit or cancel a request.
class PassageApproval extends StatelessWidget {
  const PassageApproval({
    required this.label,
    required this.passage,
    required this.live,
    required this.decide,
    this.target = '',
    this.account,
    super.key,
  });
  final String label, passage, target;
  final int? account;
  final bool live;
  final ValueChanged<bool> decide;
  static const _gold = Color(0xffffc35c), _muted = Color(0xffc6c5c4);

  Widget _sample(Widget quote, bool wide) => DecoratedBox(
    decoration: BoxDecoration(
      color: const Color(0x20ffffff),
      borderRadius: BorderRadius.circular(20),
    ),
    child: Padding(
      padding: EdgeInsets.all(wide ? 13 : 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          quote,
          Divider(height: wide ? 17 : 27, color: Colors.white12),
          Row(
            children: [
              if (live)
                ProviderMark.openai.glyph(25)
              else
                const WpGlyph(Icons.menu_book_rounded, size: 25),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      label,
                      style: const TextStyle(
                        fontSize: 17,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      live
                          ? 'OpenAI · Using ChatGPT plan'
                          : 'On this computer · Free',
                      style: const TextStyle(fontSize: 14, color: _muted),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ],
      ),
    ),
  );
  Widget _account(bool small) => DecoratedBox(
    decoration: BoxDecoration(
      color: const Color(0x20ffffff),
      borderRadius: BorderRadius.circular(20),
    ),
    child: Padding(
      padding: EdgeInsets.all(small ? 13 : 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            spacing: 12,
            children: [
              ProviderMark.openai.glyph(25),
              Expanded(
                child: Text(
                  '$label · Account $account',
                  style: const TextStyle(
                    fontSize: 17,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          const Text(
            'OpenAI receives this passage and instructions to explain it. This uses your ChatGPT plan or credits, even if you stop after sending.',
            style: TextStyle(fontSize: 15, height: 1.34, color: _muted),
          ),
        ],
      ),
    ),
  );
  ButtonStyle _decisionStyle(Color background, Color foreground) =>
      FilledButton.styleFrom(
        backgroundColor: background,
        foregroundColor: foreground,
        minimumSize: const Size(0, 46),
      ).copyWith(
        side: WidgetStateProperty.resolveWith(
          (states) => states.contains(WidgetState.focused)
              ? const BorderSide(color: _gold, width: 3)
              : BorderSide.none,
        ),
      );
  Widget _buttons() => Row(
    children: [
      Expanded(
        flex: 5,
        child: FilledButton(
          autofocus: true,
          onPressed: () => decide(false),
          style: _decisionStyle(Colors.white12, Colors.white),
          child: const Text('Cancel', textAlign: TextAlign.center),
        ),
      ),
      const SizedBox(width: 10),
      Expanded(
        flex: 6,
        child: FilledButton(
          onPressed: () => decide(true),
          style: _decisionStyle(Colors.white, Colors.black),
          child: const Text('Allow once', textAlign: TextAlign.center),
        ),
      ),
    ],
  );
  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {
      const SingleActivator(LogicalKeyboardKey.escape): () => decide(false),
    },
    child: DecoratedBox(
      decoration: const BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0xff1c1c1e), Color(0xff0a0a0b)],
        ),
      ),
      child: SafeArea(
        child: LayoutBuilder(
          builder: (_, size) {
            final small = size.maxHeight < 540,
                wide = small && size.maxWidth >= 680;
            final separated = SizedBox(height: small ? 10 : 18);
            final accountReview = account != null;
            final heading = target.isNotEmpty
                ? 'Match $target'
                : live
                ? 'Explain with ChatGPT?'
                : 'Practice an explanation?';
            final quote = Text(
              '“$passage”',
              style: TextStyle(
                fontFamily: 'Newsreader',
                fontSize: small && accountReview ? 19 : 23,
                height: 1.32,
              ),
            );
            return Center(
              child: ConstrainedBox(
                constraints: BoxConstraints(maxWidth: wide ? 760 : 508),
                child: Padding(
                  padding: EdgeInsets.all(small ? 16 : 24),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Flexible(
                        child: SingleChildScrollView(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              const Row(
                                children: [
                                  WpGlyph(
                                    Icons.verified_user_outlined,
                                    size: 19,
                                    color: _gold,
                                  ),
                                  SizedBox(width: 8),
                                  Flexible(
                                    child: Text(
                                      'WordPerch Personal',
                                      style: TextStyle(
                                        fontSize: 15,
                                        fontWeight: FontWeight.w600,
                                        color: _gold,
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                              separated,
                              Semantics(
                                header: true,
                                child: Text(
                                  heading,
                                  style: const TextStyle(
                                    fontSize: 27,
                                    height: 1.12,
                                    fontWeight: FontWeight.bold,
                                  ),
                                ),
                              ),
                              separated,
                              if (!accountReview) ...[
                                _sample(quote, wide),
                                separated,
                                Text(
                                  live
                                      ? 'OpenAI receives this sample and an instruction to explain it. One request uses your plan or credits, even if you leave before it finishes.'
                                      : 'Only this sample will be used. No account, network provider or credits are involved.',
                                  style: const TextStyle(
                                    fontSize: 15,
                                    height: 1.4,
                                    color: _muted,
                                  ),
                                ),
                                separated,
                                Text(
                                  target.isEmpty
                                      ? 'The answer returns to this reader. Your books and notes stay private.'
                                      : 'Check the code on the requesting screen. Only that screen receives the answer.',
                                  style: const TextStyle(
                                    fontSize: 14,
                                    height: 1.38,
                                    color: _muted,
                                  ),
                                ),
                              ] else ...[
                                quote,
                              ],
                            ],
                          ),
                        ),
                      ),
                      SizedBox(height: small ? 10 : 16),
                      if (accountReview) ...[
                        ConstrainedBox(
                          constraints: BoxConstraints(
                            maxHeight: size.maxHeight * .49,
                          ),
                          child: SingleChildScrollView(
                            primary: false,
                            child: _account(small),
                          ),
                        ),
                        SizedBox(height: small ? 10 : 16),
                      ],
                      _buttons(),
                    ],
                  ),
                ),
              ),
            );
          },
        ),
      ),
    ),
  );
}
