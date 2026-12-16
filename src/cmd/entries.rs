use crate::desktop;
use crate::errors::Error;

pub fn entries() -> Result<(), Error> {
    let generated = desktop::generated_entries(&desktop::applications_dir()?)?;

    if generated.is_empty() {
        println!("No generated desktop entries");

        return Ok(());
    }

    for entry in generated {
        println!("{}", entry.class);
        println!("  desktop: {}", entry.path.display());
        println!("  icon:    {}", entry.icon.display());
    }

    Ok(())
}
