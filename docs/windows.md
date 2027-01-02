# Building and testing on Windows

The installer has to be built on a Windows 10 or 11 computer (64-bit). Setting up takes a while the first time, mostly downloads.

## 1. Install what's needed

Open **PowerShell** and run these one at a time. Say yes if Windows asks for permission.

```powershell
winget install --id Git.Git -e
winget install --id OpenJS.NodeJS.LTS -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

The last one is large (several GB). It's the compiler that Rust needs on Windows.

**Close PowerShell and open it again**, then check that each of these prints a version:

```powershell
git --version
node --version
cargo --version
```

If `npm` says that running scripts is disabled, run this once and try again:

```powershell
Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
```

## 2. Get the code

```powershell
cd $HOME
git clone https://github.com/kylegeorgearch/shew-me.git
cd shew-me
npm ci
```

To update it later, run `git pull` and then `npm ci` in the same folder.

## 3. Run the tests

```powershell
cargo test --workspace
npm test
```

Some of the code only runs on Windows, so this is the first time it's tested. If anything fails, keep the whole output. It's still worth carrying on to the next step.

## 4. Build the installer

```powershell
npm run tauri build
```

The first build takes several minutes. The installer is then in `target\release\bundle\nsis\`, with a name like `Shew Me_0.2.0_x64-setup.exe`.

To try the app without installing it, run `target\release\shew-me.exe`.

## 5. Install it

Double-click the installer. It installs for the current user only, so it doesn't need an administrator.

Windows will probably say that it **protected your PC**, because the installer isn't signed. Choose **More info**, then **Run anyway**. Signing needs a paid certificate.

To remove it, use **Settings > Apps**. Designs are never touched.

## 6. Check it

**Use a copy of some designs, not the only copy**, until everything here has been checked. Copy a few folders to the USB drive to practise on.

**Browsing**
- [ ] The app opens, and no black window appears behind it
- [ ] Folders, pictures, stitch counts, sizes and colours show up
- [ ] The USB drive is in the list on the left
- [ ] With a network drive that can't be reached, the other folders still appear straight away
- [ ] The largest real folder opens and scrolls smoothly
- [ ] A design made by each program looks right next to the same design in that program
- [ ] The (?) button shows the same version as the installer's name, and the commit it was built from

**Moving and copying**
- [ ] Move a design and a folder to another folder on the USB drive, then undo
- [ ] Move a folder from C: to the USB drive, and back
- [ ] Copy a large folder to the USB drive, and note how long it takes
- [ ] Cancel a large copy. Nothing is left behind
- [ ] Hidden and read-only files keep those settings when copied
- [ ] Move a design that's open in another program. It moves, or says why it can't
- [ ] Drag designs and folders with the mouse, onto the tree and onto folders in the middle
- [ ] Close the window during a large copy. It asks first

**Deleting**
- [ ] Delete a few hundred designs at once, and try to close the window. It shows how it's getting on, and asks before closing
- [ ] Delete a design from C:. It's in the Recycle Bin and can be restored
- [ ] Delete a design from the USB drive. It's in the Recycle Bin and can be restored
- [ ] Delete a design from a drive with no Recycle Bin, such as a memory stick. It says why it can't, and the design is still there

**USB drive**
- [ ] Unplug the drive while a folder on it is open. The app says so
- [ ] Plug it back in. The folder opens again by itself
- [ ] Plug it in with a different letter. The app offers to open the folder there
- [ ] "Safely remove" works while the app is open

**Opening designs**
- [ ] Double-clicking a design opens it in the installed embroidery program
- [ ] A kind of file with no program set up gives a clear message

**Zip files**
- [ ] A real zip file opens like a folder, with pictures of the designs in it
- [ ] Unzip a whole zip file, then undo. The unzipped folder is in the Recycle Bin
- [ ] Unzip a design into a folder that already has a colour list with the same name, then undo. The colour list is still there
- [ ] Unzip two designs from a zip file to a folder on the USB drive
- [ ] Unzip with "Move the zip file to the Recycle Bin afterwards" ticked
- [ ] A zip file with a password says that it needs one

**Finding duplicates**
- [ ] Each set of matching designs is on its own row
- [ ] Tick two sets and choose “Zip selected…”. There is one zip file for each of them in a folder called “duplicates”, and the other sets are untouched. The zipped designs are in the Recycle Bin, and one Undo puts everything back
- [ ] Tick a set and choose “Move to…”. The first design stays, unless you untick that
- [ ] Match designs that look the same, on the whole USB drive. Note how long comparing takes, and check that the sets really are the same design. Changing how many stitches apart they can be looks again
- [ ] Zip a set on the USB drive. If it has no Recycle Bin, the designs stay where they are and it says why

**Converting to PES**
- [ ] Convert a DST and a HUS file. Both open in the embroidery program, the right size and the right way up
- [ ] The embroidery machine reads a converted file, shows its picture, and stops at each colour
- [ ] Sew a small converted design on scrap fabric before trusting it with a real project
- [ ] Convert with “Move the originals into a folder afterwards” ticked. The originals and their colour lists go into the folder, and one Undo puts everything back

**Cleaning up**
- [ ] Clean up a copy of a real folder, not the original. Nothing to do with sewing is listed
- [ ] Remove a few kinds. They're in the Recycle Bin and can be restored
- [ ] Try the C: drive and your own user folder. It refuses both
- [ ] Look through the whole USB drive, and note how long it takes

**The app itself**
- [ ] Settings stay as they were after closing and opening the app
- [ ] Choose each kind of units in Settings. Sizes, hoops and the largest design size all change
- [ ] Search with “Only broken designs” ticked. Everything listed really is damaged
- [ ] Clear the thumbnails in Settings. The space used drops to nothing, and pictures come back when a folder is opened
- [ ] With “Show files that aren’t designs” ticked, a PDF opens in its usual program, and a program or shortcut is refused
- [ ] Opening the app twice shows the window that's already open
- [ ] It works after restarting the computer, and opens the last folder

Report anything that isn't right on the [issues page](https://github.com/kylegeorgearch/shew-me/issues). Leave out personal folder names, and don't attach designs, as most are copyrighted.
