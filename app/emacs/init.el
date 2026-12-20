;;; init.el --- the Emacs without a window that runs tezcatl's intents  -*- lexical-binding: t; -*-
;; Started by `tzp emacs start' (emacs -Q --daemon), asked by emacsclient --eval. No emacs-vent, no port.
(defvar tzp-state (expand-file-name "tezcatlipoca/emacs/" (or (getenv "XDG_CACHE_HOME") "~/.cache")))
(make-directory tzp-state t)
(setq user-emacs-directory tzp-state
      create-lockfiles nil make-backup-files nil auto-save-default nil
      eval-expression-print-length nil eval-expression-print-level nil
      debug-on-error nil ring-bell-function #'ignore use-short-answers t)
(prefer-coding-system 'utf-8)
;; nobody sees a minibuffer here: git must fail rather than ask
(setenv "GIT_TERMINAL_PROMPT" "0")
(unless (locate-library "magit") (require 'package) (package-initialize))
(require 'magit)
