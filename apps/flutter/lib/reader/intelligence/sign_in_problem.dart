import '../i18n/language.dart';

String? signInProblem(ReaderStrings words, String? code) {
  if (code == null) return null;
  bool about(String topic) => code.endsWith('_$topic');
  return switch (code) {
    'openrouter_sign_in_failed' => words.optionsAiProblemOpenrouterRejected,
    'openrouter_sign_in_code_format' => words.optionsAiProblemOpenrouterFormat,
    'openrouter_credit' => words.optionsAiProblemOpenrouterCredit,
    'openrouter_account' => words.optionsAiProblemOpenrouterAccount,
    'openrouter_unavailable' => words.optionsAiProblemOpenrouterUnreachable,
    'codex_sign_in_setting' => words.optionsAiProblemCodexSetting,
    'ai_provider_not_found' => words.optionsAiProblemProviderOff,
    'unreachable' => words.optionsAiUnreachable,
    _ when about('sign_in_busy') => words.optionsAiProblemBusy,
    _ when about('sign_in_code_format') => words.optionsAiProblemFormat,
    _ when about('sign_in_invalid') => words.optionsAiProblemInvalid,
    _ when about('handoff_invalid') => words.optionsAiProblemHandoff,
    _ when about('handoff_other_reader') => words.optionsAiProblemOtherReader,
    _ when about('sign_in_failed') => words.optionsAiProblemCodeFailed,
    _ when about('sign_in_setting') => words.optionsAiProblemSetting,
    _ when about('agreement_changed') || about('agreement_required') =>
      words.connectTermsChanged,
    _ when about('adults_only') => words.connectTermsAdults,
    _ when about('operator_only') => words.optionsAiProblemOperatorOnly,
    _ when code.startsWith('credential_') => words.optionsAiKeyFailed,
    _ => null,
  };
}
