import {
  Body,
  CodeInline,
  Container,
  Head,
  Heading,
  Html,
  Link,
  Preview,
  Text,
} from "@react-email/components";

interface MagicLinkEmailProps {
  loginUrl?: string;
  code?: string;
}

export function MagicLinkEmail({
  loginUrl = "https://example.com/login?token=example-token",
  code = "428 913",
}: MagicLinkEmailProps) {
  return (
    <Html>
      <Head />
      <Preview>Your Acme sign-in link</Preview>
      <Body style={body}>
        <Container style={container}>
          <Heading style={heading}>Sign in to Acme</Heading>
          <Link href={loginUrl} style={link}>
            Click here to sign in
          </Link>
          <Text style={text}>Or enter this code:</Text>
          <CodeInline style={codeStyle}>{code}</CodeInline>
          <Text style={muted}>If you did not ask to sign in, ignore this email.</Text>
        </Container>
      </Body>
    </Html>
  );
}

MagicLinkEmail.PreviewProps = {} satisfies MagicLinkEmailProps;

export default MagicLinkEmail;

const body = { backgroundColor: "#ffffff", fontFamily: "system-ui, sans-serif" };
const container = { margin: "40px auto", padding: "0 24px", maxWidth: "480px" };
const heading = { fontSize: "22px", color: "#18181b" };
const link = { fontSize: "15px", color: "#2563eb", textDecoration: "underline" };
const text = { fontSize: "15px", color: "#3f3f46" };
const codeStyle = {
  fontSize: "20px",
  letterSpacing: "4px",
  padding: "8px 12px",
  backgroundColor: "#f4f4f5",
};
const muted = { fontSize: "13px", color: "#71717a", marginTop: "24px" };
