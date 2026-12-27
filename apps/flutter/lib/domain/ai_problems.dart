const _names = {
  'claude': ('Claude', 'Your Claude plan'),
  'codex': ('ChatGPT', 'Your ChatGPT plan'),
  'openrouter': ('OpenRouter', 'Your OpenRouter account'),
  'provider': ('Your AI account', 'Your AI account'),
};

const longestMessage = 12000;
const tooLong =
    'Your message is too long. Send up to 12,000 characters at a time. Nothing was sent.';
const aiTurnedOff =
    'AI is turned off for you on this server. Its owner can turn it on for you. Nothing was sent.';

const aiNotOnThisTv = 'Turn this on from your phone.';

String? aiRefusal(String code) =>
    code == 'permission_denied' ? aiTurnedOff : aiProblem(code);

String? aiProblem(String code) {
  final known = switch (code) {
    'tv_ai_off' || 'tv_ai_by_use_off' => aiNotOnThisTv,
    'ai_project_full' => 'A project can have 20 books.',
    'too_many_ai_projects' =>
      'You have 50 projects. Delete one you no longer use first.',
    'ai_project_not_found' => 'That project is gone.',
    'ai_thread_busy' =>
      'A chat here is still being answered. Try again when it’s done.',
    'ai_task_stopped' => 'Stopped. Nothing more will be sent.',
    'ai_model_required' =>
      'Connect an AI account in Settings, under AI accounts, to use this.',
    'ai_answer_empty' =>
      'The model didn’t answer this time. Try again or pick another model.',
    'ai_turn_budget' =>
      'This question took more time or more looking up than one answer may use. Try again, or ask about less at once.',
    'ai_answer_unusable' =>
      'The model answered, but WordPerch couldn’t match it to your book, so it isn’t shown. Try again or pick another model.',
    'intelligence_book_private' ||
    'ai_book_private' ||
    'book_private_from_ai' =>
      'This book is kept private from AI. Nothing was sent.',
    'intelligence_account_required' || 'provider_not_found' =>
      'The AI account you chose isn’t connected any more. Nothing was sent.',
    'intelligence_limit_daily' =>
      'You’ve reached today’s AI limit. Nothing was sent.',
    'intelligence_limit_monthly' =>
      'You’ve reached this month’s AI limit. Nothing was sent.',
    'intelligence_limit_spend' =>
      'You’ve reached your AI spending limit. Nothing was sent.',
    'provider_grant_required' =>
      'Your AI settings changed while this was being answered. Try again.',
    'provider_task_unsupported' =>
      'This model can’t do that in WordPerch. Choose another model.',
    'remote_provider_consent_required' =>
      'Allow your AI key in Settings, under AI accounts, before WordPerch sends it any text.',
    'openrouter_free_consent_required' =>
      'Accept the free-models notice in Settings, under AI accounts, first.',
    'openrouter_spend_limits_required' =>
      'Set a spending limit for your OpenRouter key in Settings, under AI accounts, first.',
    'openrouter_free_busy' ||
    'local_provider_busy' => 'The model is busy. Try again in a moment.',
    'openrouter_credit' =>
      'Your OpenRouter key’s credit is used up. Raise it at openrouter.ai.',
    'openrouter_quota' =>
      'This could cost more than your limit for one request. Raise it in Settings, under AI accounts.',
    'local_provider_unavailable' =>
      'The model didn’t answer. Try again in a moment.',
    _ => null,
  };
  if (known != null) return known;
  final split = code.indexOf('_');
  final named = split < 0 ? null : _names[code.substring(0, split)];
  if (named == null) return null;
  final (name, plan) = named;
  return switch (code.substring(split + 1)) {
    'signed_out' =>
      '$name is signed out. Sign in again in Settings, under AI accounts.',
    'account' || 'quota' || 'credit' =>
      '$plan won’t answer right now. You may have reached its limit. Check your plan, or try again later.',
    'unavailable' =>
      '$name didn’t answer. Your server may still be setting it up or updating it. Try again in a few minutes.',
    'failed' =>
      '$name couldn’t finish this answer. Try again, or choose another model.',
    'not_allowed' =>
      '$name tried something WordPerch doesn’t allow, so this answer was stopped. Try again, or choose another model.',
    'outcome_unknown' =>
      '$name stopped partway. Check your plan’s usage before trying again.',
    'busy' =>
      '$name is still working on your last request. Try again in a moment.',
    'unsupported' => '$name can’t do this in WordPerch. Choose another model.',
    'cancelled' => 'Stopped. Nothing more will be sent.',
    'agreement_required' || 'agreement_changed' =>
      'Before $name can answer, read what it keeps and agree to it in Settings, under Intelligence. Nothing was sent.',
    'adults_only' =>
      '$name is only for people who are 18 or older. Choose another model.',
    'operator_only' =>
      'Only your server’s owner can use $name here. Choose another model.',
    _ => null,
  };
}
