//! The model against the page, step by step. Every trace in `tests/traces` is a run of the real page (see README.md
//! there): the same steps go into the model, which must show the same words and ask the engine for the same things.

#[path = "parity/replay.rs"]
mod replay;

macro_rules! runs {
    ($($test:ident $trace:literal)*) => { $( #[test] fn $test() { super::replay::replay($trace); } )* };
}
/// Runs that stop where the other half of the crate is not written yet.
macro_rules! waiting {
    ($why:literal: $($test:ident $trace:literal)*) => {
        $( #[test] #[ignore = $why] fn $test() { super::replay::replay($trace); } )*
    };
}

/// The window as it comes up on a PC that has the pack.
mod smoke {
    runs! {
        window "smoke"
    }
}

/// The start, the first download, an install and what the window says in every state.
mod start {
    runs! {
        changes "start-changes"
        done "start-done"
        done_early "start-done-early"
        done_mod "start-done-mod"
        done_mods "start-done-mods"
        done_none "start-done-none"
        done_pack "start-done-pack"
        done_practice "start-done-practice"
        done_skins "start-done-skins"
        dropped_gameinfo "start-dropped-gameinfo"
        dropped_mods "start-dropped-mods"
        dropped_newer "start-dropped-newer"
        dropped_plain "start-dropped-plain"
        early "start-early"
        early_failed "start-early-failed"
        early_hold "start-early-hold"
        early_needsapp "start-early-needsapp"
        early_offline "start-early-offline"
        early_runs "start-early-runs"
        fail_again "start-fail-again"
        fail_details "start-fail-details"
        fail_fault "start-fail-fault"
        fail_lost "start-fail-lost"
        fail_lost_tab "start-fail-lost-tab"
        fail_mixed "start-fail-mixed"
        fail_mixed_fault "start-fail-mixed-fault"
        fail_nolog "start-fail-nolog"
        fail_nolog_fault "start-fail-nolog-fault"
        fail_nowhy "start-fail-nowhy"
        fail_plain "start-fail-plain"
        fail_threw "start-fail-threw"
        fail_title "start-fail-title"
        fail_undo "start-fail-undo"
        failed "start-failed"
        first "start-first"
        first_atonce "start-first-atonce"
        first_kept "start-first-kept"
        first_lost "start-first-lost"
        first_newer "start-first-newer"
        first_small "start-first-small"
        fresh "start-fresh"
        game_found "start-game-found"
        game_runs "start-game-runs"
        hold "start-hold"
        install "start-install"
        install_left "start-install-left"
        install_practice "start-install-practice"
        kept "start-kept"
        last "start-last"
        last_dropped "start-last-dropped"
        last_fresh "start-last-fresh"
        last_newer "start-last-newer"
        lost "start-lost"
        needsapp "start-needsapp"
        newer_long "start-newer-long"
        newer_mod "start-newer-mod"
        newer_mods "start-newer-mods"
        newer_none "start-newer-none"
        newer_pack "start-newer-pack"
        newer_plain "start-newer-plain"
        offline "start-offline"
        plain "start-plain"
        ready "start-ready"
        unreadable_mods "start-unreadable-mods"
        view_failed "start-view-failed"
        view_none "start-view-none"
        view_offline "start-view-offline"
    }
}

/// "Full list", the FPS total and the finished screen.
mod full {
    runs! {
        bare "full-bare"
        copy "full-copy"
        done_first "full-done-first"
        done_new "full-done-new"
        done_plain "full-done-plain"
        done_same "full-done-same"
        done_update "full-done-update"
        dropped "full-dropped"
        flat "full-flat"
        fresh "full-fresh"
        fresh_plain "full-fresh-plain"
        new "full-new"
        own_240 "full-own-240"
        same "full-same"
        updated_mods "full-updated-mods"
        updated_off "full-updated-off"
        updated_pack "full-updated-pack"
    }
    waiting! { "needs the row actions (act.rs)":
        changes "full-changes"
        done_change "full-done-change"
        done_loss "full-done-loss"
        done_rows "full-done-rows"
        done_same_rows "full-done-same-rows"
        done_unread "full-done-unread"
        estimate "full-estimate"
        less "full-less"
        many "full-many"
        own "full-own"
        preset "full-preset"
        preset_mix "full-preset-mix"
        total "full-total"
    }
    waiting! { "needs the pack's rows read from the setup (Pack::read)":
        rows "full-rows"
    }
}

/// Picks kept and recalled, "Use everything recommended", a pasted setup.
mod memory {
    runs! {
        copy "memory-copy"
        copy_own "memory-copy-own"
        forget_aside "memory-forget-aside"
        kept_restart "memory-kept-restart"
        last_all "memory-last-all"
        last_fresh "memory-last-fresh"
        last_gone "memory-last-gone"
        last_skin "memory-last-skin"
        last_stale "memory-last-stale"
        last_touched "memory-last-touched"
        paste_aside "memory-paste-aside"
        paste_aside_twice "memory-paste-aside-twice"
        paste_from "memory-paste-from"
        paste_full "memory-paste-full"
        paste_getting "memory-paste-getting"
        paste_installing "memory-paste-installing"
        paste_kept "memory-paste-kept"
        paste_lost "memory-paste-lost"
        paste_mix "memory-paste-mix"
        paste_odd "memory-paste-odd"
        paste_problems "memory-paste-problems"
        paste_rest "memory-paste-rest"
        paste_same "memory-paste-same"
        paste_skins "memory-paste-skins"
        paste_sol "memory-paste-sol"
        paste_sol_here "memory-paste-sol-here"
        paste_twice "memory-paste-twice"
        paste_use "memory-paste-use"
        plan "memory-plan"
        plan_mix "memory-plan-mix"
        rows_less "memory-rows-less"
    }
    waiting! { "needs the row actions (act.rs)":
        keep_follows "memory-keep-follows"
        keep_mods "memory-keep-mods"
        keep_own "memory-keep-own"
        keep_pick "memory-keep-pick"
        keep_run "memory-keep-run"
        last_aside "memory-last-aside"
        last_undone "memory-last-undone"
        paste_pick "memory-paste-pick"
        paste_sol_back "memory-paste-sol-back"
        plan_between "memory-plan-between"
        plan_byhand "memory-plan-byhand"
    }
    waiting! { "needs the pack's rows read from the setup (Pack::read)":
        paste_nosol "memory-paste-nosol"
        plan_pack "memory-plan-pack"
        rows_kept "memory-rows-kept"
        rows_last "memory-rows-last"
        rows_paste "memory-rows-paste"
    }
}

/// Everything said about updates, the versions panel, the game folder.
mod update {
    runs! {
        alone "update-alone"
        changes "update-changes"
        changes_far "update-changes-far"
        changes_gap "update-changes-gap"
        changes_new "update-changes-new"
        current "update-current"
        done "update-done"
        downloading "update-downloading"
        failed "update-failed"
        folder "update-folder"
        folder_lost "update-folder-lost"
        getting "update-getting"
        installing "update-installing"
        log_days "update-log-days"
        log_nodays "update-log-nodays"
        log_none "update-log-none"
        log_one_side "update-log-one-side"
        log_short "update-log-short"
        menu "update-menu"
        menu_none "update-menu-none"
        menu_out "update-menu-out"
        menu_shut "update-menu-shut"
        offline "update-offline"
        pack "update-pack"
        pack_changes "update-pack-changes"
        pack_dropped "update-pack-dropped"
        pack_failed "update-pack-failed"
        pack_fresh "update-pack-fresh"
        pack_many "update-pack-many"
        pack_mods "update-pack-mods"
        pack_panel "update-pack-panel"
        pack_waits "update-pack-waits"
        restart_busy "update-restart-busy"
        restart_link "update-restart-link"
        stale "update-stale"
        touched "update-touched"
        welcome "update-welcome"
        welcome_lost "update-welcome-lost"
        welcome_unknown "update-welcome-unknown"
    }
    waiting! { "needs the pack's rows read from the setup (Pack::read)":
        pack_rows "update-pack-rows"
    }
}

/// Undo, "Remove everything" and the clean-up of old backups.
mod back {
    runs! {
        asking_game "back-asking-game"
        cancel "back-cancel"
        clean "back-clean"
        clean_away "back-clean-away"
        comes "back-comes"
        done "back-done"
        failed "back-failed"
        fails "back-fails"
        first "back-first"
        game "back-game"
        late "back-late"
        lost "back-lost"
        practice "back-practice"
        remove "back-remove"
        steps "back-steps"
        ways "back-ways"
        went "back-went"
    }
}
