import 'package:material_ui/material_ui.dart';

import '../../ui/glass_menu.dart';
import '../../ui/press.dart';
import '../../ui/surfaces.dart';
import '../../ui/tokens.dart' show UiCorner;
import '../../ui/typography.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../password_field.dart' show LoginFields;
import 'director.dart';
import 'page.dart';
import 'pieces.dart';

class PerchAccountStep extends StatelessWidget {
  const PerchAccountStep(
    this.director, {
    required this.name,
    required this.password,
    required this.library,
    required this.address,
    required this.busy,
    required this.submit,
    required this.invitation,
    required this.help,
    this.others = const [],
    this.provider,
    this.problem,
    this.proven = false,
    this.changeServer,
    this.page,
    super.key,
  });
  final PerchDirector director;
  final GlobalKey<PerchPageState>? page;
  final TextEditingController name, password;
  final String library, address;
  final String? problem;
  final bool busy, proven;
  final VoidCallback submit, invitation, help;
  final VoidCallback? changeServer;
  final (String, VoidCallback)? provider;
  final List<(String, VoidCallback)> others;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return PerchPage(
      director,
      key: page,
      step: PerchStep.account,
      title: w.signInTitle,
      subtitle: PerchServerButton(
        library,
        address,
        change: busy ? null : changeServer,
      ),
      form: LoginFields(
        proven: proven,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            PerchGroup([
              PerchField(
                director: director,
                controller: name,
                label: w.settingsUsername,
                enabled: !busy,
                hints: const [AutofillHints.username],
                changed: () => director.reader = name.text,
              ),
              PerchField(
                director: director,
                controller: password,
                label: w.settingsPassword,
                enabled: !busy,
                secret: true,
                gaze: PerchGaze.away,
                hints: const [AutofillHints.password],
                action: TextInputAction.done,
                submit: submit,
              ),
            ]),
            gap(14),
            PerchButton(
              busy ? w.setupSigninSigningIn : w.optionsAccountSignIn,
              busy ? null : submit,
            ),
            if (problem case final message?)
              Padding(
                padding: const EdgeInsets.fromLTRB(4, 10, 4, 0),
                child: PerchMessage(message, wrong: true),
              ),
            if (provider case (final label, final run)?) ...[
              gap(10),
              PerchButton(label, busy ? null : run, main: false),
            ],
            if (others.isNotEmpty) gap(6),
            for (final (label, run) in others)
              PerchLink(label, busy ? null : run, strong: true),
          ],
        ),
      ),
      foot: PerchFoot([
        PerchLink(w.clientIHaveAnInvitation, busy ? null : invitation),
        PerchLink(w.signInHelp, busy ? null : help),
      ]),
    );
  }
}

class PerchServerButton extends StatelessWidget {
  const PerchServerButton(this.library, this.address, {this.change, super.key});
  final String library, address;
  final VoidCallback? change;

  Future<void> _open(BuildContext context) async {
    final chosen = await showGlassPopover<bool>(
      context,
      dismiss: MaterialLocalizations.of(context).modalBarrierDismissLabel,
      origin: AlignmentDirectional.topCenter,
      width: 269,
      dims: false,
      builder: (context) => _ServerMenu(library, address, change != null),
    );
    if (chosen ?? false) change?.call();
  }

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    return Builder(
      builder: (context) => Press(
        context.words.perchServerButton(library),
        () => _open(context),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: palette.fill,
                borderRadius: BorderRadius.circular(UiCorner.card),
              ),
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 34),
                child: Padding(
                  padding: const EdgeInsetsDirectional.fromSTEB(14, 6, 10, 6),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 5,
                    children: [
                      Flexible(
                        child: Text(
                          library,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: type(
                            PhoneText.second.size,
                            weight: FontWeight.w500,
                            tracking: -.2,
                            height: 1.35,
                            color: palette.ink,
                          ),
                        ),
                      ),
                      WpGlyph(
                        Icons.keyboard_arrow_down_rounded,
                        size: 17,
                        color: palette.ink.withValues(alpha: .6),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
        radius: 22,
      ),
    );
  }
}

class _ServerMenu extends StatelessWidget {
  const _ServerMenu(this.library, this.address, this.canChange);
  final String library, address;
  final bool canChange;

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context), w = context.words;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(14, 8, 14, 10),
          child: MergeSemantics(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 3,
              children: [
                Text(
                  library,
                  style: type(
                    17,
                    weight: FontWeight.w600,
                    tracking: -.2,
                    height: 1.3,
                    color: palette.ink,
                  ),
                ),
                Text(
                  address,
                  style: type(
                    PhoneText.note.size,
                    height: 1.35,
                    color: perchQuiet(context),
                  ),
                ),
              ],
            ),
          ),
        ),
        if (canChange) ...[
          SizedBox(height: .5, child: ColoredBox(color: palette.line)),
          Press(
            w.perchDifferentServer,
            () => Navigator.pop(context, true),
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 14),
                child: Align(
                  alignment: AlignmentDirectional.centerStart,
                  heightFactor: 1,
                  child: Text(
                    w.perchDifferentServer,
                    style: type(
                      PhoneText.body.size,
                      weight: FontWeight.w500,
                      tracking: -.2,
                      color: palette.ink,
                    ),
                  ),
                ),
              ),
            ),
            radius: UiCorner.card,
          ),
        ],
      ],
    );
  }
}
