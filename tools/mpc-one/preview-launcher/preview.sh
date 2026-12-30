#!/bin/sh
# MPC 3.11 Mode menu. Run one offline editor test in this folder only.
set -euC
cd "${AZ0X_SCRIPT_SRCDIR:?Missing launcher folder}"
[ -f ./mpfree ] && [ ! -L ./mpfree ] || exit 1
# A second tap must not launch a second renderer or overwrite a result.
[ ! -e sampler.png ] && [ ! -e preview.log ] && [ ! -L preview.log ] || exit 0
exec > preview.log 2>&1
# A copy over SMB may arrive without the owner's execute permission.
if [ ! -x ./mpfree ]; then
    chmod u+x ./mpfree
fi
exec ./mpfree --preview-sampler
